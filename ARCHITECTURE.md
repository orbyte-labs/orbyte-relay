# Architecture

The Tauri window runs React and TypeScript. Rust owns the project picker, credentials, durable sessions, network calls, agent policy and subprocess lifecycle. A packaged build needs no Orbyte daemon or public listener.

| Module | Responsibility |
| --- | --- |
| src/main.tsx | Project and thread navigation, task lifecycle, file inspector and keyboard commands |
| src/components.tsx | Model configuration, Markdown, diffs and decision dialogs |
| schedule.rs | SQLite job claims, recurring sandbox checks and local report generation |
| worktree.rs | Explicit Git worktree creation at HEAD |
| runtime/*.cjs | In-container MCP stdio client and Chromium pipe automation |
| host.rs | IPC commands, exclusive task lease, cancellation token and native picker |
| storage.rs | SQLite snapshots with Windows DPAPI via vault.rs and interrupted-task recovery |
| agent.rs | Context budget, context boundaries, multi-hunk replacements, review gates and observations |
| project.rs | Discovery, path validation, bounded reads and conflict checks |
| terminal.rs | Pinned Docker images, filtered snapshots, output and timeout |
| model.rs and cli.rs | Provider schemas via catalog.rs, input validation via attachments.rs, direct SSE streams, platform credentials and opt-in CLI invocations |
| scenarios.rs | Loopback provider fixture and end-to-end policy tests |

## A turn

1. Resolve the saved project and acquire the active task lease. Save the user message and Running status.
2. Handle an explicit local command or assemble context from at most 600 paths, root AGENTS.md, events since the last compact note and the current request.
3. Call the selected adapter. HTTP deltas travel over a task-specific Tauri channel. The parser waits for stream termination before tool dispatch.
4. Check the action against Plan mode and project policy. Send the exact request to the review dialog. A single-use decision unblocks the waiting future.
5. Keep proposed replacements in memory. Run any required verification against the proposed snapshot and review the final writes. Capture the observation, persist a checkpoint and repeat for up to the selected call limit (16 by default). A nonzero final command, missing completion marker, denial or timeout cannot count as a successful test.
6. Save the terminal status. A crash leaves the last persisted Running snapshot marked Interrupted at next startup. Continuing sends a new request, never replays a pending approval.

A finished response is a model result. Verify claims against the command record and working tree.

## Design references

The [Codex agent loop](https://developers.openai.com/blog/codex-as-a-platform) informed the separation between observations and execution. [Claude Code permissions](https://code.claude.com/docs/en/permissions) informed the per-action review flow. [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) informed the extension boundaries. [Tauri capabilities](https://v2.tauri.app/security/capabilities/) narrow window access. See the [OpenAI stream format](https://developers.openai.com/api/reference/resources/chat/subresources/completions/streaming-events/) and [Anthropic events](https://platform.claude.com/docs/en/build-with-claude/streaming) for the two HTTP decoders. Relay has its own implementation and does not bundle these other agents.
