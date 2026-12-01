use super::{Projection, QueryBaseline, QueryResult, validate};
use crate::{
    error::{FailureReason, OkfError, Result},
    fingerprint::canonicalize::sha256_hex,
};
use serde::{
    Serialize,
    de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Number, Value};
use std::{fmt, io};

const BASELINE_DOMAIN: &str = "okf-query-baseline:1";
const RESULT_DOMAIN: &str = "okf-query-result:1";
const PROJECTION_DOMAIN: &str = "okf-query-projection:1";

/// Bounds applied before a saved artifact is converted into typed query evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecodeLimits {
    max_bytes: usize,
    max_depth: usize,
}

impl Default for DecodeLimits {
    fn default() -> Self {
        Self {
            max_bytes: 32 * 1024 * 1024,
            max_depth: 64,
        }
    }
}

impl DecodeLimits {
    pub fn new(max_bytes: usize, max_depth: usize) -> Result<Self> {
        if max_bytes == 0 || !(1..=127).contains(&max_depth) {
            return Err(OkfError::usage(
                "query decode limits require positive bytes and a depth in 1..=127",
            ));
        }
        Ok(Self {
            max_bytes,
            max_depth,
        })
    }

    pub fn max_bytes(self) -> usize {
        self.max_bytes
    }
    pub fn max_depth(self) -> usize {
        self.max_depth
    }
}

/// Parse JSON with duplicate-key, size, and depth checks before use as codec input.
pub fn decode_json(bytes: &[u8], limits: DecodeLimits) -> Result<Value> {
    if bytes.len() > limits.max_bytes {
        return Err(OkfError::usage(format!(
            "query artifact exceeds {} bytes",
            limits.max_bytes
        )));
    }
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = StrictValue {
        remaining_depth: limits.max_depth,
    }
    .deserialize(&mut deserializer)
    .map_err(|error| json_error(&error))?;
    deserializer.end().map_err(|error| json_error(&error))?;
    Ok(value)
}

struct StrictValue {
    remaining_depth: usize,
}

impl<'de> DeserializeSeed<'de> for StrictValue {
    type Value = Value;

    fn deserialize<D: serde::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for StrictValue {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a finite JSON value")
    }

    fn visit_bool<E: Error>(self, value: bool) -> std::result::Result<Value, E> {
        Ok(Value::Bool(value))
    }
    fn visit_unit<E: Error>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_i64<E: Error>(self, value: i64) -> std::result::Result<Value, E> {
        Ok(Value::from(value))
    }
    fn visit_u64<E: Error>(self, value: u64) -> std::result::Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_f64<E: Error>(self, value: f64) -> std::result::Result<Value, E> {
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| Error::custom("non-finite JSON number"))
    }

    fn visit_str<E: Error>(self, value: &str) -> std::result::Result<Value, E> {
        Ok(Value::String(value.into()))
    }
    fn visit_string<E: Error>(self, value: String) -> std::result::Result<Value, E> {
        Ok(Value::String(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> std::result::Result<Value, A::Error> {
        let remaining_depth = self
            .remaining_depth
            .checked_sub(1)
            .ok_or_else(|| Error::custom("maximum JSON nesting depth exceeded"))?;
        let mut items = Vec::new();
        while let Some(value) = sequence.next_element_seed(Self { remaining_depth })? {
            items.push(value);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> std::result::Result<Value, A::Error> {
        let remaining_depth = self
            .remaining_depth
            .checked_sub(1)
            .ok_or_else(|| Error::custom("maximum JSON nesting depth exceeded"))?;
        let mut fields = Map::new();
        while let Some(key) = object.next_key::<String>()? {
            if fields.contains_key(&key) {
                return Err(Error::custom(format!("duplicate JSON object key {key:?}")));
            }
            fields.insert(key, object.next_value_seed(Self { remaining_depth })?);
        }
        Ok(Value::Object(fields))
    }
}

fn json_error(error: &serde_json::Error) -> OkfError {
    OkfError::usage(format!("invalid query artifact JSON: {error}"))
}

fn serialize<T: Serialize>(value: &T) -> Result<Value> {
    serde_json::to_value(value)
        .map_err(|error| OkfError::Internal(format!("could not serialize query evidence: {error}")))
}

fn canonical_json(value: &Value, output: &mut Vec<u8>) -> Result<()> {
    let write_error =
        |error| OkfError::Internal(format!("could not encode query evidence: {error}"));
    match value {
        Value::Object(fields) => {
            let mut entries: Vec<_> = fields.iter().collect();
            entries.sort_unstable_by_key(|(key, _)| *key);
            output.push(b'{');
            for (index, (key, value)) in entries.into_iter().enumerate() {
                if index > 0 {
                    output.push(b',');
                }
                serde_json::to_writer(&mut *output, key).map_err(write_error)?;
                output.push(b':');
                canonical_json(value, output)?;
            }
            output.push(b'}');
        }
        Value::Array(items) => {
            output.push(b'[');
            for (index, value) in items.iter().enumerate() {
                if index > 0 {
                    output.push(b',');
                }
                canonical_json(value, output)?;
            }
            output.push(b']');
        }
        _ => serde_json::to_writer(output, value).map_err(write_error)?,
    }
    Ok(())
}

fn checksum(domain: &str, value: &Value) -> Result<String> {
    let mut contents = domain.as_bytes().to_vec();
    contents.push(b'\n');
    canonical_json(value, &mut contents)?;
    Ok(sha256_hex(&contents))
}

/// Hash a semantic input with canonical JSON under the caller's versioned ASCII domain.
pub fn semantic_sha256(domain: &str, value: &impl Serialize) -> Result<String> {
    if domain.is_empty() || !domain.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(OkfError::usage(
            "query digest domains must use nonempty printable ASCII without spaces",
        ));
    }
    checksum(domain, &serialize(value)?)
}

fn artifact_checksum(value: &impl Serialize, domain: &str, field: &str) -> Result<String> {
    let mut value = serialize(value)?;
    value
        .as_object_mut()
        .expect("query artifact is a struct")
        .remove(field);
    checksum(domain, &value)
}

pub(super) fn baseline_checksum(value: &QueryBaseline) -> Result<String> {
    artifact_checksum(value, BASELINE_DOMAIN, "baseline_sha256")
}
pub(super) fn result_checksum(value: &QueryResult) -> Result<String> {
    artifact_checksum(value, RESULT_DOMAIN, "result_sha256")
}
pub(super) fn projection_checksum(value: &Projection) -> Result<String> {
    artifact_checksum(value, PROJECTION_DOMAIN, "projection_sha256")
}

/// Count the compact JSON bytes, including escapes, without buffering an encoded payload.
/// Evidence uses JSON numbers and string keys. Canonical key ordering leaves its size unchanged.
pub(crate) fn encoded_size(value: &impl Serialize) -> Result<usize> {
    #[derive(Default)]
    struct Count(usize);

    impl io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self.0.saturating_add(bytes.len());
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut count = Count::default();
    serde_json::to_writer(&mut count, value).map_err(|error| {
        OkfError::Internal(format!("could not measure query evidence: {error}"))
    })?;
    Ok(count.0)
}

fn encode<T: Serialize>(value: &T, validate: impl FnOnce(&T) -> Result<()>) -> Result<Vec<u8>> {
    let limits = DecodeLimits::default();
    let size = encoded_size(value)?;
    if size > limits.max_bytes() {
        return Err(OkfError::classified(
            FailureReason::ResourceLimit,
            format!("query artifact exceeds {} bytes", limits.max_bytes()),
        ));
    }
    validate(value)?;
    let mut bytes = Vec::with_capacity(size);
    canonical_json(&serialize(value)?, &mut bytes)?;
    decode_json(&bytes, limits)
        .map_err(|error| OkfError::classified(FailureReason::ResourceLimit, error.to_string()))?;
    Ok(bytes)
}

fn decode<T: Serialize>(
    bytes: &[u8],
    limits: DecodeLimits,
    deserialize: impl FnOnce(&Value) -> std::result::Result<T, serde_json::Error>,
) -> Result<T> {
    let input = decode_json(bytes, limits)?;
    let typed = deserialize(&input).map_err(|error| json_error(&error))?;
    // Serde may treat an omitted optional member as null. A saved record must explicitly
    // retain each required operand and nullable slot. The typed wire form defines that shape.
    if serialize(&typed)? != input {
        return Err(OkfError::usage(
            "query artifact has omitted or noncanonical record members",
        ));
    }
    Ok(typed)
}

pub fn encode_result(value: &QueryResult) -> Result<Vec<u8>> {
    encode(value, validate::result)
}

pub fn decode_result(bytes: &[u8], limits: DecodeLimits) -> Result<QueryResult> {
    let value = decode(bytes, limits, |value| super::ResultWire::deserialize(value))?;
    validate::result(&value)?;
    Ok(value)
}

pub fn encode_baseline(value: &QueryBaseline) -> Result<Vec<u8>> {
    encode(value, validate::baseline)
}

pub fn decode_baseline(bytes: &[u8], limits: DecodeLimits) -> Result<QueryBaseline> {
    let value = decode(bytes, limits, |value| {
        super::BaselineWire::deserialize(value)
    })?;
    validate::baseline(&value)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_json_golden_vector() {
        let input = br#"{"z":[],"n":null,"e":{},"f":1.0,"fraction":[-0.0,1.25],"i":1,"\u00e9":"\u2603\u0001\n","\ud83d\ude00":"quote: \"\\"}"#;
        let value = decode_json(input, DecodeLimits::default()).unwrap();
        let mut bytes = Vec::new();
        canonical_json(&value, &mut bytes).unwrap();
        assert_eq!(encoded_size(&value).unwrap(), bytes.len());
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            r#"{"e":{},"f":1.0,"fraction":[-0.0,1.25],"i":1,"n":null,"z":[],"é":"☃\u0001\n","😀":"quote: \"\\"}"#
        );
        assert_eq!(
            semantic_sha256("okf-query-baseline:1", &value).unwrap(),
            "f278a83b73a92cb0315f5fd3666fb516d3ad8ba5052688b2ad686f37aec6700c"
        );
    }

    #[test]
    fn finite_float_round_trips_without_changing_its_number_encoding() {
        let value = Value::from(f64::from_bits(1_793_966_070_040_574_642));
        let mut bytes = Vec::new();
        canonical_json(&value, &mut bytes).unwrap();
        assert_eq!(bytes, b"9.627541611999899e-189");
        assert_eq!(decode_json(&bytes, DecodeLimits::default()).unwrap(), value);
    }

    #[test]
    fn duplicate_keys_nonfinite_values_and_excess_depth_are_rejected() {
        let limits = DecodeLimits::new(128, 2).unwrap();
        for input in [
            r#"{"a":{"x":0,"\u0078":1}}"#,
            "[NaN]",
            "[1e500]",
            "[[[]]]",
            "null null",
        ] {
            assert!(decode_json(input.as_bytes(), limits).is_err(), "{input}");
        }
        assert!(decode_json(b"[[null]]", limits).is_ok());
        assert!(decode_json(b"null", DecodeLimits::new(3, 2).unwrap()).is_err());
    }
}
