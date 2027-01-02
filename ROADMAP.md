# Release gates

| Stage | Scope and acceptance |
| --- | --- |
| Initial desktop | Local project, thread history, direct model adapters, optional CLI adapters, read-only planning, review, command capture, Git helpers and undo. Test with deterministic model fixtures. |
| v0.2 candidate | Run the full UI against live hosted and offline models. Confirm repository questions, bug repair, multi-file work, rejection, test failures, diff accuracy, restart, provider switching and offline use. Exercise a clean Windows installation. |
| Execution hardening | Review Linux container isolation, CLI descendants and Windows DPAPI migration, use handle-relative file access, add resource accounting and external review. |
| Coding workspace | Add language diagnostics, provider-specific price controls, durable pause across restarts, automatic context summarization and interactive terminals. |
| Extensions | Versioned SDK, MCP OAuth and session recovery, isolated process tools, skill packages, hooks, profiles and compatibility tests. |
| Computer use | Add trace comparison to isolated Playwright runs. Require app-specific Windows accessibility tests before expanding beyond the experimental Calculator adapter. |
| Orchestration | Parallel worktree coordination, worker health and restart recovery, delegation, independent budgets and replay. |
| Stable distribution | Sign packages, review licenses, publish verified binary inventories alongside the source SBOM, validate clean install and upgrades, document supported Windows versions, then qualify macOS and Linux. |

A green fixture test is evidence for the runtime. It cannot establish a model's coding accuracy or certify host isolation.

## Next product decisions

1. **Make failures reproducible.** Store a per-run manifest of snapshot digest, tool versions, approval decisions, test outcomes and changed paths. Offer a sanitized local export. Verify that fixtures with API keys and private paths cannot appear in exports.
2. **Bring failures back to the developer.** Add a local inbox for scheduled reports with a comparison against the last successful run. Let users turn a report into a draft task with one click. Never submit it automatically.
3. **Improve model setup.** Discover installed loopback models on request, check tool support using a public fixture and show provider availability, latency and usage. Keep cloud probes separate from local discovery. Never pull model weights implicitly.
4. **Compare changes visually.** Add Playwright screenshot baselines for desktop and mobile widths, redaction and per-project retention controls. Require approval before exporting traces or sending screenshots to a model.
5. **Extend native controls carefully.** Evaluate [Microsoft UFO](https://github.com/microsoft/UFO), [Windows-MCP](https://github.com/CursorTouch/Windows-MCP) and [pywinauto](https://github.com/pywinauto/pywinauto) against disposable Windows sessions. Test denied actions, multiple windows, focus changes, secure fields, localized labels and recovery. Keep generic desktop automation out of unattended schedules.
