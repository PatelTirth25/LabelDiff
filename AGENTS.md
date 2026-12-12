# Working on LabelDiff

1. Read [BUILD_PLAN.md](BUILD_PLAN.md), [PROGRESS.md](PROGRESS.md), and the current workspace state before you start. Read `docs/architecture.md`, relevant ADRs and module READMEs when they exist. State the task ID, prerequisites, expected changes, planned checks and any open questions before editing. Implement one task per request.
2. Keep canonical identity, persistence, label versions, matching and publication in Rust. Python produces proposals, and TypeScript consumes the API contracts. Keep domain rules in their owning module.
3. Make the smallest coherent change and preserve existing behavior. Explain why any new dependency, service, broad refactor or API/schema change is needed. Get approval when the change expands task scope.
4. Add focused tests or checks, including a negative case. Run the applicable commands and report actual exit statuses. Record a blocker when a prerequisite prevents a check.
5. Use synthetic or appropriately licensed fixtures. Keep real credentials, secret-bearing logs, private records and copyrighted source material out of fixtures. Get explicit approval before destructive database commands, external uploads, live retailer scraping or production changes. Ask before migrating a non-disposable database.
6. Show the changed files and explain the request or data flow, important functions, failure modes and tradeoffs where applicable. Identify any generated code that has not been reviewed.
7. Append an entry to `PROGRESS.md` with evidence and a proposed commit message. Leave the task checkbox unchecked for human review and stop before the next task.
