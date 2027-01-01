# Release gates

| Stage | Scope and acceptance |
| --- | --- |
| Initial desktop | Local project, thread history, direct model adapters, optional CLI adapters, read-only planning, review, command capture, Git helpers and undo. Test with deterministic model fixtures. |
| v0.2 candidate | Run the full UI against live hosted and offline models. Confirm repository questions, bug repair, multi-file work, rejection, test failures, diff accuracy, restart, provider switching and offline use. Exercise a clean Windows installation. |
| Execution hardening | Review Linux container isolation, CLI descendants and Windows DPAPI migration, use handle-relative file access, add resource accounting and external review. |
| Coding workspace | Add language diagnostics, provider-specific price controls, durable pause across restarts, automatic context summarization and interactive terminals. |
| Extensions | Versioned SDK, remote MCP transports, isolated process tools, skill packages, hooks, profiles and compatibility tests. |
| Computer use | Live web navigation beyond static offline fixtures, visual assertions, Windows accessibility and user-visible screenshot and input approval. |
| Orchestration | Parallel worktree coordination, scheduling while the app is closed, delegation, independent budgets and replay. |
| Stable distribution | Sign packages, review licenses, publish verified binary inventories alongside the source SBOM, validate clean install and upgrades, document supported Windows versions, then qualify macOS and Linux. |

A green fixture test is evidence for the runtime. It cannot establish a model's coding accuracy or certify host isolation.
