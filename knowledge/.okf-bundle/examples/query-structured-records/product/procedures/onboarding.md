---
type: Procedure
title: Account onboarding
stable-id: PROC-017
description: Account creation and access review
tags: [security, production]
relations:
  - kind: implements
    target: /policies/access-control.md
    qualifier: production
norms:
  - modality: obliges
    bearer: /teams/platform.md
    action: review-account-access
    trigger: account-created
    discharge: access-reviewed
    deadline:
      within: 24
      unit: hours
      from: account-created
evidence-file: evidence/onboarding.csv
---
Create the account and arrange its access review.
