---
type: Guide
audience: user
title: Install OKF
description: Install a release, verify its checksum, and check CLI/plugin compatibility.
---
# Install OKF

The OKF agent plugin in this checkout requires a stable CLI version `>=0.7.0, <0.8.0`.
Choose a compatible published release or build the CLI from the same checkout as the plugin.
The OKF document format version is v0.2. When upgrading a shared bundle, update its readers
before adopting manifest v2. See the [migration guides](../reference/migrations/index.md).

## Install a release archive

Download the archive for your platform from [GitHub Releases](https://github.com/briareus-io/okf/releases):
macOS Apple Silicon (`aarch64-apple-darwin`), macOS Intel (`x86_64-apple-darwin`),
Linux ARM64 (`aarch64-unknown-linux-musl`), or Linux Intel/AMD (`x86_64-unknown-linux-musl`).
Download `SHA256SUMS` from the same release and compare the archive's SHA-256 using
`shasum -a 256 ARCHIVE` (macOS) or `sha256sum ARCHIVE` (Linux). Once the checksum matches, extract the archive. From its directory,
copy the executable to a directory on your PATH. For example, if `~/.local/bin` exists:

```sh
cp okf "$HOME/.local/bin/okf"
```

If needed, create the destination directory first with `mkdir -p "$HOME/.local/bin"`.
Give the installed file execute permission:

```sh
chmod +x "$HOME/.local/bin/okf"
```

Ensure that directory is on your PATH. For the current shell you can use
`export PATH="$HOME/.local/bin:$PATH"`. Check which version runs:

```sh
okf version
```

Expect the release version you downloaded.

## Use the standalone installer

Select a published release with an `install.sh` asset. Enter its numeric version when
prompted, such as the digits following the `v` in its release tag.

```sh
printf 'OKF release version: '
read -r okf_version
curl --fail --location --proto '=https' --proto-redir '=https' \
  "https://github.com/briareus-io/okf/releases/download/v${okf_version}/install.sh" -o install.sh
```

Review the downloaded file, then install that same version:

```sh
sh install.sh "$okf_version"
```

The optional installer detects your platform, verifies the archive checksum, checks that the
binary runs, and installs to `~/.local/bin`. It needs curl, tar, and sha256sum or shasum;
it does not need Rust, Python, GitHub CLI, or an existing OKF installation. Supply a second
argument to choose another installation directory. To update or roll back, select that
release's version. It does not edit shell configuration or use administrator privileges.
Add `~/.local/bin` to PATH in your shell configuration if needed. An older `okf` elsewhere
on PATH can take precedence; check `command -v okf` and `okf version`.

## Build from a checkout

From the repository root, build the CLI and put its directory on PATH for the current shell:

```sh
cargo build --locked -p okf-cli
export PATH="$PWD/target/debug:$PATH"
okf version
```

If you use the plugin, run `sh plugins/okf/scripts/check-cli.sh` from the same checkout to
confirm that it accepts the selected executable. Skills run this compatibility check before
using the CLI. Installation and upgrades are manual.

## Platform details

The macOS release workflow signs binaries with Developer ID and submits them for notarization.
The standalone executable has no stapled ticket, so Gatekeeper may need internet access
to check notarization. macOS builds use deployment target 13.0; see release notes for
tested platforms and limitations.
Git-based operations require `git` on PATH.

Official binaries include `url-sources` for explicit remote artifact retrieval with
`artifact show --fetch`. URL fingerprint refresh does not use the CLI network client.
Local operations work offline. See [release maintenance](../contributing/release-process.md) for the publishing process.
