# Security policy

## Supported versions

Only the latest release gets security fixes. If you run an older version, update to the latest release first.

## Report a security problem

Do not open a public issue, a discussion or a pull request for a security problem. Report the problem in private:

1. Open the **Security** tab of this repository.
2. Click **Report a vulnerability**.
3. Fill in the form and submit it.

Put these items in the report:

- The version or the commit that you tested.
- The install method: the Docker image, Docker Compose or a build from source.
- The steps that show the problem.
- The effect: what an attacker can read or change.

Do not put real visitor data, real keys or real passwords in the report.

One person maintains this project, so answers are not immediate. If the report is correct, the maintainer publishes a fix and then makes the advisory public.

## Scope

These problems are in scope:

- A guest who reads the reports of a site that is not public.
- An account that a stranger creates without the setup token.
- A person who reads or changes a site with no access to it.
- A stored IP address, a cookie on a tracked site, or another way to follow a visitor for more than one day.
- An event or an import file that runs code, changes other sites or stops the server.
- An API key, a password or a Google key that shows in a page, a log or an error.

These facts are by design:

- Anyone can send events for a site, because the script is public. The `Origin` header does not prove the sender.
- An editor can export the data of a site and import other data. An administrator and an API key can read all sites.
- A public site shows its reports to anyone with the address.
