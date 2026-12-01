# Preparing the worked example

The files in this directory are ready to inspect. These steps explain how the example was assembled.

## Record a source and its claim

In an empty working directory, create a bundle named `bundle`.

```sh
okf init bundle
```

Save the service configuration beside the bundle.

Example file: [service.txt](service.txt).

Copy it to a stable location inside the bundle.

```sh
okf artifact put references/service.txt @service.txt bundle
```

Create the note with the initial claim.

```sh
okf add notes/service bundle --type Note --title "Service retries" --description "Retry behavior from the service configuration" --body "The service retries twice."
```

Record where the claim came from. A source with `kind=file` resolves from the bundle root.

```sh
okf edit notes/service bundle --add-source 'resource=references/service.txt,kind=file'
```
