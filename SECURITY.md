# Security Policy

## Supported versions

No releases have been published yet. Security fixes land on the `main`
branch only.

## Reporting a vulnerability

Please report vulnerabilities **privately** through GitHub Security
Advisories (“Report a vulnerability” on this repository). Do **not** open
a public issue or pull request that describes the problem.

We aim to acknowledge reports within **7 days**.

## Scope notes

- The daemon is intended to listen on **localhost** only.
- Agents run the user’s installed CLIs with the **user’s own permissions**
  and credentials.
- Treat anything that lets untrusted input reach agent tools, the local
  API, or process control as in scope.
