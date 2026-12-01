# Preparing the worked example

The files in this directory are ready to inspect. These steps explain how the example was assembled.

## Create a small policy bundle

Start in an empty working directory. Create a bundle called `product` and run each command
from its parent directory.

```sh
okf init product
```

Add the policy the procedure implements.

```sh
okf add policies/access-control product --type Policy --title "Access control" --body "Review account access."
```

Add the team that owes the review.

```sh
okf add teams/platform product --type Team --title "Platform team" --body "Platform operations."
```

Save this ontology in the bundle root. The reference selectors identify target
concepts. The relationship declarations pair each target with the kind and attributes authored
in the **same list item**. The `evidence-file` property is plain text.

Example file: [product/ontology.yaml](product/ontology.yaml).

Create the `procedures` directory and save the onboarding document. It names both targets
and gives each an authored role.

Example file: [product/procedures/onboarding.md](product/procedures/onboarding.md).

Check the effective nested types declared for `Procedure`.

```sh
okf ontology show Procedure product
```

The output includes the nested deadline fields and both relationship rules. Lint the
actual values in the procedure.

```sh
okf lint product --json
```

For a schema error, correct the ontology. For a value finding, inspect the concrete field
path in the concept. For example, setting `norms[0].deadline.within` to zero violates the
declared minimum of one. The command may also report ordinary navigation findings for a
fresh bundle. Changing a shared field type affects every type that uses it.
