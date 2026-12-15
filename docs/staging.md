# TLS staging

The single-host staging profile uses a loopback Axum API, one reevaluation worker, and the built SvelteKit Node adapter behind Caddy. Use a private network or access-controlled test host, a TLS certificate valid for the intended name, and a separate database and evidence store. Use least-privilege runtime credentials and separate migration credentials. For a hosted install, run the launcher under the host supervisor and route only approved staging traffic to the gateway. [Caddy reverse proxy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy) · [SvelteKit Node adapter](https://svelte.dev/docs/kit/adapter-node)

## Build and start

```sh
cargo build --release --locked --manifest-path rust/Cargo.toml -p labeldiff-api --target-dir rust/target
pnpm --dir web install --frozen-lockfile
pnpm --dir web build
```

Capture a pre-change backup and apply migrations with approval on the selected staging database. Set `DATABASE_URL` only in the launcher environment.

```sh
APP_ENV=staging rust/target/release/labeldiff-api migrate
export EVIDENCE_DIR=/path/to/staging-evidence
export LABELDIFF_SITE=https://staging.example.test:8443
export LABELDIFF_TLS_CERT=/path/to/staging-cert.pem
export LABELDIFF_TLS_KEY=/path/to/staging-key.pem
export NOTIFICATION_MODE=off
make stage
```

The gateway binds to loopback unless `LABELDIFF_EDGE_BIND` specifies a staging interface. It routes `/v1/*`, `/healthz`, and `/readyz` to Axum and the application pages to SvelteKit. It denies `/admin`, `/internal`, and `/ops` and their descendants. The staging API enables consumer sessions with Secure cookies and omits reviewer and machine routes even on loopback. Browser sign-in goes through the web form, which issues the browser cookie for both web and API paths. Keep staging reviewer and import work in a separate trusted operator workflow.

## Probes and operations

| Signal | Meaning |
| --- | --- |
| `/healthz` | The API process can answer an HTTP probe. |
| `/readyz` | The database is reachable and the applied migration versions and checksums match this binary. |
| Loopback `http://127.0.0.1:8081/ops/metrics` | Cumulative API requests and 4xx/5xx responses, pending outbox events, queued, retrying, running and dead jobs, oldest queued job age, and digest failures/uncertainty. |
| Worker process status | The foreground launcher exits nonzero if any service exits unexpectedly. Have the host supervisor track or restart it. |

Application logs use named fields for addresses, job IDs, and stable failure reasons. The gateway excludes request access and HTTP error logs. It sends an origin-only referrer policy so URLs carrying unsubscribe tokens stay out of referrers and same-origin forms retain an origin for validation. Keep session headers, bodies, tokenized URLs, and raw evidence out of external logs. Alert on readiness failures, unexpected supervisor restarts, sustained 5xx counts, and growing outbox age or dead-letter counts. The process request counters reset on restart. [Fetch origin handling](https://fetch.spec.whatwg.org/#append-a-request-origin-header)

`make test-operations` verifies an encrypted backup restored into a fresh database, TLS with a trusted test certificate, production SSR, session and cache isolation, blocked paths, and worker drainage. `make test-operations-e2e` also uses Playwright for a browser sign-in and same-origin API fetch.

## Rollback

Stop writers and the gateway before changing the active release. Preserve the failed release's logs and database for diagnosis. If no schema migration was applied, restart the preceding binary and its matching web build against the same database and check readiness. If the database migration set changed, restore the pre-change archive into a separate environment and start the matching binary and web build against that target. Reapply rights changes and account withdrawals before re-opening it. Reconcile any externally delivered digests and post-backup writes before switching traffic. [Backup and restore](backup-restore.md)
