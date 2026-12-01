---
type: Task
role: technician
state: planned
readings:
- target: okf://garden.procedures/operations.md#applicability
  section:
  - Operations
  - Applicability
  purpose: Establish the conditions governing every operation.
  required: true
- target: okf://garden.procedures/operations.md#recovery
  section:
  - Operations
  - Recovery
  purpose: Restore water safely after a failed check.
  required: true
- target: okf://garden.procedures/technician-checklist
  purpose: Prepare the assigned maintenance steps.
  required: true
use_case: meter-replacement
specifications:
- okf://garden.specifications/meter-replacement
title: Replace the irrigation meter
description: A baseline task with declared cross-bundle readings.
depends_on:
- /isolate-water
generated:
  by: process:synthetic-fixture
  at: 2026-11-01T00:00:00Z
stale_after: 2027-12-01T00:00:00Z
---
# Replace the irrigation meter

## Acceptance criteria

Install the replacement meter, record its calibration reading, and demonstrate safe recovery.
An exact required section must resolve before the dependent maintenance step.
