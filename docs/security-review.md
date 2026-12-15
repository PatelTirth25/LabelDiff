# T6.03 defensive security review · 15 December 2026

| Area | Verified behavior |
| --- | --- |
| Exposure | The API mounts reviewer and machine routes on loopback only in local/test mode. The loopback staging mode enables consumer routes with Secure cookies. The built web app defaults to production and returns 404 for reviewer pages and reviewer evidence handlers. |
| Authentication and object access | Consumer routes validate that the signed-in account is still active. Owner queries scope specs, notifications, uploads, and digest settings to the account. Reviewer and import tokens remain separate. Account deletion invalidates other sessions and the original key. |
| Request forgery | SvelteKit checks the browser origin for private mutations. Axum requires the consumer mutation header. The review and consumer cookie identifiers are separate, and the browser cookie uses Secure over HTTPS. |
| Request and upload limits | The API caps unauthenticated consumer registration and sign-in attempts at 30 and 60 per minute, respectively, across the service. The provider uses its existing per-owner and shared counters. Four shared upload slots bound buffers before body extraction, and two decode slots bound CPU work. JPEG and PNG uploads retain the 5 MiB, pixel and dimension limits. |
| Input and model output | Typed JSON and parameterized SQL handle request values. The draft endpoint treats model output as untrusted and validates the rules and evidence quotes independently. |
| Secrets and logs | Only application tracing targets are enabled. The fixture checks trace-level output for fixture tokens, session cookies, account keys, private notes, email addresses, and the database URL. The M3 built-web fixture checks that server-only credentials and upstream configuration stay out of browser bundles. |

The global auth counters suit the local workflow. A future public gateway still needs scoped ingress limits, TLS and trusted forwarding, access and error log field policies, and an established private reviewer access path. Keep cookie headers, authorization headers, URLs carrying unsubscribe tokens, request bodies, and private evidence out of external access logs. [OWASP authentication](https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html) · [OWASP upload guidance](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html) · [OWASP logging](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html)

## Dependency advisories

Use OSV Scanner with the three resolved lockfiles and local advisory archives. The scanner reads public databases downloaded independently of the project and matches versions offline. [OSV supported lockfiles](https://google.github.io/osv-scanner/supported-languages-and-lockfiles/)

OSV Scanner 2.7.1 checked 254 Cargo, 16 Python, and 255 npm entries using the 15 December 2026 advisories. It exited 1 with one informational result for `chrono` 0.4.46. The advisory marks the crate unmaintained and lists no patched release. The scan reported zero vulnerability findings. The project uses `chrono` in the database adapters, wire types, and matcher, so moving to a maintained date/time library calls for a separate compatibility change. [RustSec RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)

```sh
osv-scanner scan source --offline --offline-vulnerabilities \
  -L rust/Cargo.lock -L python/uv.lock -L web/pnpm-lock.yaml
```
