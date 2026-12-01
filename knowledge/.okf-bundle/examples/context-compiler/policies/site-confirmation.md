---
type: Policy
tags:
- role:technician
- use:meter-replacement
applicability: unknown
effect: preference
artifacts:
- kind: artifact
  resource: https://example.invalid/site-layout.csv
  required: false
  purpose: Optional site evidence; deliberately not fetched.
title: Site confirmation
description: An optional candidate whose applicability requires more evidence.
generated:
  by: process:synthetic-fixture
  at: 2026-11-01T00:00:00Z
stale_after: 2027-12-01T00:00:00Z
verified:
- by: process:synthetic-review
  at: 2026-11-15T00:00:00Z
---
# Site confirmation

The fixture does not record whether the site uses a bypass line.
