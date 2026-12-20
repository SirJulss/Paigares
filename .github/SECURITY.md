# Security

Please report security problems privately through GitHub, never in a public issue: in this repository open **Security**, then **Report a vulnerability** ([direct link](https://github.com/SirJulss/paigares/security/advisories/new)). The report and the answers stay visible only to you and the maintainer until a fix is out. Leave note content out of the report.

Helpful details: the version, the platform (app, browser or home server), the server mode, the steps to reproduce, and what an attacker gains.

## Supported versions

| Version | Security fixes |
| --- | --- |
| 1.0 pre-releases (branch `main`) | yes, in the next pre-release |
| 0.3 (branch `v0.3`) | no; 1.0 replaces it |

## What counts

In scope are the apps, the home server and its compose setup, sync, pairing and invitations, the web UI, the importers, the LaTeX and Typst export, and the photo pipeline.

These are design decisions, not vulnerabilities:

- The home server's admin can read every note. Version 1 has no end-to-end encryption, and the sharing screen says so.
- The server is meant to be reached only through Tailscale or WireGuard. Exposing it to the internet is not supported.
