# Boot a QA Instance

`qa/up.sh <name> <port>` starts one container with its own volume. The name must start with `qa-`. An instance needs approximately 45 MB of memory and is ready in 15 seconds.

The script prints JSON with these fields: `name`, `url`, `accounts` (the email, the password and the access of `admin`, `editor` and `viewer`), `sites` and `api_key`.

To test a branch, build its image. Then select it with `QA_IMAGE`:

```sh
docker build -t plume:fix .
QA_IMAGE=plume:fix qa/up.sh qa-fix 18090
```

`qa/down.sh <name>` removes one instance and its data. `qa/down.sh --all` removes all instances.
