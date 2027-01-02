# Security model

## Trust boundaries

The developer selects a directory through a native picker. Rust binds the canonical path to a random session ID in SQLite. The webview supplies a session ID for subsequent operations. The packaged webview loads bundled assets, has a content security policy, and has only window controls from Tauri core. Application IPC is privileged. A compromised webview could act as the user. Never point the development window at an untrusted server.

Treat model text, repositories, project instructions, command output and remote services as untrusted. Markdown renders without raw HTML, image fetching or clickable model links. The model proposes a single typed JSON action. Unknown fields fail deserialization. Rust selects the action and awaits a random, single-use decision bound to the pending request. Denial stops the loop. Plan mode rejects writes, restores and commands in Rust. Each window owns its approval gate. A process permits four active leases across distinct folder paths. Nested roots and filesystem aliases can overlap. Multiple app instances and other editors can still race.

## Files

Project discovery skips hidden paths, common secret names and output folders. Indexing respects ignore files, but ignore rules are not an authorization mechanism. Direct reads validate relative components, reject Windows device names and reparse points, and accept bounded UTF-8 text. File names and up to 8 KB of root AGENTS.md are automatically included in model context. Files can contain secrets under innocent names. Read the proposed disclosure carefully.

An existing file must be read during the task before replacement. Rust checks the previous contents again before persisting a same-directory temporary file. Newly created files use no-clobber persistence. Checkpoints can reverse existing unredacted file edits when the current bytes still match. Undo does not remove new files or reverse command effects. Replacement can change ACLs, metadata or hard link relationships. Path checks cannot prevent a hostile concurrent filesystem swap, hard-link exposure or reads through all special filesystems. Use a private local checkout without untrusted writers.

## Processes and network

Command requests start disabled. Each argument vector requires approval. For local commands the desktop sends an archive of indexed project files and staged edits to a new, digest-pinned Linux container through the local Docker engine. Git inspection also includes selected Git metadata, potentially including sensitive historical objects. Ignore rules cannot sanitize a repository. A program can print any snapshot content to the model. Inspect the selected project and provider before approving.

Containers have no network or host mounts, run as UID 65534 with all capabilities dropped, have a read-only root and use temporary storage. Limits include one CPU, 512 MiB memory, 96 tasks (256 for Chromium threads) and a 90 second execution timeout. Cleanup is best effort after interruption. Trust the installed Docker CLI, daemon, images, host kernel and PATH. A container cannot protect against a compromised daemon. Run unfamiliar projects in a disposable VM. Relay never retries failed project commands directly on the host.

The desktop stages model writes in memory. A required verification command must succeed before apply. After approval Relay checks the tested snapshot digest when available and checks old file contents. Review the command and changes to tests yourself. Exit status alone cannot establish correctness. If a later replacement fails, Relay attempts to undo earlier writes only while their contents still match. A crash, concurrent edits or a second filesystem failure can leave partial results. Rewind only handles unredacted pre-existing files. Compaction changes future model context but does not erase stored records. Use version control and keep backups.

Attachments are sent as task context, potentially repeatedly. History can include names, model quotations and derived text. Only share files you would send to the selected provider.

Direct HTTP providers use fixed destinations, redirects and proxy discovery disabled, bounded events and timeouts. Local-only mode rejects remote providers and external CLI adapters. A local server may forward prompts to a cloud model. Verify its configuration or enforce egress restrictions separately.

CLI adapters are separate trusted applications. Selecting one permits invocation for each model turn. Relay passes a prompt on stdin in a temporary directory. Codex receives read-only, ephemeral, ignore-user-config and disabled shell/plugin flags. Claude receives bare mode, an empty tools list, strict MCP configuration and no session persistence. Flags depend on CLI version. Neither the working directory nor these settings provide process isolation. A CLI may access credentials and use its own services. No CLI binary ships with Relay.

## Automation boundaries

Creating a worktree is a user-triggered host Git action. Relay disables hooks, system and global Git configuration, submodule recursion and protocols for checkout, and rejects local filter configuration. Use trusted repositories and an updated Git installation. Worktrees share repository metadata and are not security boundaries.

Interactive tool calls require command approval. Each scheduled sandbox job instead has standing permission for its exact argument vector against **future** project snapshots, including future versions of scripts. Only authorize trusted folders. A scheduled local model review sends the selected file to the configured loopback provider. Its output is stored as a report and never dispatched. A local model service can forward data independently. Remove jobs before deleting their thread. Job payloads and results use the session vault. IDs and timers are metadata. Runs are serialized by the background worker. A conflict with an active folder can produce a failed report.

Project browser checks use a static loopback server and private DevTools pipes in a disposable Docker container without outbound networking. Chromium runs with its inner sandbox disabled inside the existing non-root, capability-limited container. Use trusted static fixtures and synthetic input only. The browser image is built locally from a pinned base with Alpine packages at build time. Its local tag is trusted. Rebuild to obtain package updates. There is no access to personal browser profiles or login sessions.

## Remote tools and background jobs

Local only, Plan and disabled commands each block online tools. An approved request uses HTTPS on port 443 with a fixed DNS answer set for the operation. Relay rejects private destinations, custom proxies, redirects and embedded user credentials. This filter cannot detect every private service on publicly routed addresses. Use an outbound firewall where appropriate.

Live Chromium has no project mount or network interface to the internet. The Rust broker fetches up to 64 same-origin GET requests, 4 MiB per response and 12 MiB total, without forwarding browser headers, cookies or request bodies. URLs can transmit typed values. The broker supplies content type and body and omits other response headers, including CSP. Results can differ from a normal browser. Only use trusted sites with disposable test data.

Remote MCP sends discovery and call requests with any saved bearer token for the exact normalized URL. Servers see arguments and can cause external side effects. Cancellation cannot recall data already sent. Never give tools broad credentials. Arguments and observations may reach history and the selected model.

A separate worker is opt-in for the signed-in session. It checks a per-user marker and desktop lock before claiming due work in SQLite. Reopening the UI or disabling the worker can leave an existing job finishing in the background. A paused or removed job rejects stale reports. No remote browser or remote MCP jobs are accepted.

## Computer use and voice

The virtual Linux desktop has a private X server in a resource-limited, networkless container without project or host mounts. The desktop image is built locally. Screen frames go to the current window. A replay starts a fresh container, and typed text, note contents and the active window title may reach history and the selected model. Only enter synthetic data. Sessions stop after five idle minutes or fifteen minutes total. Browser and Playwright tests use a separate snapshot that can include project files.

The Windows Calculator adapter is an explicit manual desktop action. It uses a fixed PowerShell script and Microsoft UI Automation to invoke a restricted set of Calculator buttons after native confirmation. No general shell, arbitrary window targeting or global keystroke injection is exposed. The action clears the Calculator display and can affect its history. A cancelled or interrupted operation may leave partial input. Existing Calculator windows, localized versions and desktop policies can affect availability.

Speech runs in a dedicated WebAssembly worker using locally bundled files verified during the build. The CSP allows WebAssembly compilation. No speech recognition endpoint is contacted. Audio is decoded in memory and recordings have a 60 second limit. Dictation inserts a draft. A recognized navigation or mode command requires confirmation. Review any text before sharing it with a provider.

## Persistence

API credentials use OS storage or environment variables. Keys entered in the UI briefly exist in webview memory. They are not part of the provider prompt. Redaction of user content and tool output is best effort. Windows uses per-user DPAPI for session payloads, titles and paths in relay.sqlite. Other platforms use plaintext. Same-user processes, earlier plaintext backups, database remnants and metadata remain risks. Back up before migration and protect the original Windows profile. Theme and pinned IDs use webview storage. Protect the OS account and disk. Removing a thread does not guarantee forensic erasure or revoke credentials.

## Before stable distribution

Require independent review of IPC, subprocess handling, key storage and file operations, native process isolation, signed artifacts, dependency and license review, migration and recovery drills, adversarial testing and live provider contracts. Report concerns privately using [SECURITY.md](SECURITY.md).
