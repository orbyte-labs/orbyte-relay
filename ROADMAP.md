# Release gates

| Stage | Scope and acceptance |
| --- | --- |
| Developer alpha | Local project, thread history, direct model adapters, optional CLI adapters, read-only planning, review, command capture, Git helpers and undo. Test with deterministic model fixtures. |
| v0.1 candidate | Run the full UI against live hosted and offline models. Confirm repository questions, bug repair, multi-file work, rejection, test failures, diff accuracy, restart, provider switching and offline use. Exercise a clean Windows installation. |
| Execution hardening | Isolate processes and their descendants, enforce egress controls, protect sensitive local history, use handle-relative file access, add resource accounting and external review. |
| Coding workspace | Search file contents, edit with diagnostics, add incremental patches, per-task token and cost limits, pause and resume, better context compaction and interactive terminal support. |
| Extensions | Versioned SDK, MCP client, isolated process tools, skill packages, hooks, profiles and compatibility tests. |
| Computer use | Disposable browser profiles, Playwright verification, Windows accessibility and user-visible screenshot and input approval. |
| Orchestration | Multiple isolated worktrees, scheduling, delegation, independent budgets and replay. |
| Stable distribution | Sign packages, review licenses, publish SBOMs, validate clean install and upgrades, document supported Windows versions, then qualify macOS and Linux. |

A green fixture test is evidence for the runtime. It cannot establish a model's coding accuracy or certify host isolation.
