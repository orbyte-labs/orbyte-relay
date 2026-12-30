# Security model

## Trust boundaries

The developer selects a directory through a native picker. Rust binds the canonical path to a random session ID in SQLite. The webview supplies a session ID for subsequent operations. The packaged webview loads bundled assets, has a content security policy, and has only window controls from Tauri core. Application IPC is privileged. A compromised webview could act as the user. Never point the development window at an untrusted server.

Treat model text, repositories, project instructions, command output and remote services as untrusted. Markdown renders without raw HTML, image fetching or clickable model links. The model proposes a single typed JSON action. Unknown fields fail deserialization. Rust selects the action and awaits a random, single-use decision bound to the pending request. Denial stops the loop. Plan mode rejects writes, restores and commands in Rust. One active task is permitted per application process. Multiple app instances and other editors can still race.

## Files

Project discovery skips hidden paths, common secret names and output folders. Indexing respects ignore files, but ignore rules are not an authorization mechanism. Direct reads validate relative components, reject Windows device names and reparse points, and accept bounded UTF-8 text. File names and up to 8 KB of root AGENTS.md are automatically included in model context. Files can contain secrets under innocent names. Read the proposed disclosure carefully.

An existing file must be read during the task before replacement. Rust checks the previous contents again before persisting a same-directory temporary file. Newly created files use no-clobber persistence. Checkpoints can reverse existing unredacted file edits when the current bytes still match. Undo does not remove new files or reverse command effects. Replacement can change ACLs, metadata or hard link relationships. Path checks cannot prevent a hostile concurrent filesystem swap, hard-link exposure or reads through all special filesystems. Use a private local checkout without untrusted writers.

## Processes and network

Command requests start disabled and require explicit approval for each argument vector. The runtime resolves a limited list of programs on absolute PATH entries, removes most inherited variables, closes stdin, limits captured output and times out after 90 seconds. This is **not an OS sandbox**. A permitted interpreter, Git helper or build script can execute arbitrary code as the user. Descendants may survive cancellation. Never approve commands from a repository you do not trust. Do not run elevated.

Direct HTTP providers use fixed destinations, redirects and proxy discovery disabled, bounded events and timeouts. Local-only mode rejects remote providers and external CLI adapters. A local server may forward prompts to a cloud model. Verify its configuration or enforce egress restrictions separately.

CLI adapters are separate trusted applications. Selecting one permits invocation for each model turn. Relay passes a prompt on stdin in a temporary directory. Codex receives read-only, ephemeral, ignore-user-config and disabled shell/plugin flags. Claude receives bare mode, an empty tools list, strict MCP configuration and no session persistence. Flags depend on CLI version. Neither the working directory nor these settings provide process isolation. A CLI may access credentials and use its own services. No CLI binary ships with Relay.

## Persistence

API credentials use OS storage or environment variables. Keys entered in the UI briefly exist in webview memory. They are not part of the provider prompt. Redaction of user content and tool output is best effort. Prompts, file excerpts, output and diffs may remain in plaintext at the app-local data directory in relay.sqlite. Theme and pinned IDs use webview storage. Protect the OS account and disk. Removing a thread does not guarantee forensic erasure or revoke credentials.

## Before stable distribution

Require independent review of IPC, subprocess handling, key storage and file operations, native process isolation, signed artifacts, dependency and license review, migration and recovery drills, adversarial testing and live provider contracts. Report concerns privately using [SECURITY.md](SECURITY.md).
