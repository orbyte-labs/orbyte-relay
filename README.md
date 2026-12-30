# Orbyte Relay

A local-first desktop workspace for making and reviewing code changes with an AI agent. Open a folder, choose a model, ask for a plan, and review each proposed action. No Orbyte account, telemetry service or hosted agent is required.

**Windows developer alpha · Apache-2.0** • [Security model](SECURITY_MODEL.md) • [Roadmap](ROADMAP.md) • [Contributing](CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/dark.png">
  <img alt="Relay's new thread screen with project selection and model controls" src="docs/light.png">
</picture>

## Try it on Windows

Install Git, Node.js 24 with npm, stable Rust with Cargo, the Microsoft C++ Build Tools with a Windows SDK and WebView2. See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Use a trusted checkout for development.

```powershell
git clone https://github.com/orbyte-labs/orbyte-relay.git
cd orbyte-relay
npm ci --ignore-scripts
npm run tauri -- dev
```

Build an unsigned local NSIS installer with `npm run tauri -- build`. The first compilation downloads dependencies. If using GNU windres on Windows, choose a target directory without spaces.

1. Open a trusted project with **Ctrl+O**. Try **Code → Files** or type `/read README.md`. Neither requires a model.
2. Under **Models**, set the exact ID of a downloaded model served by Ollama, LM Studio or llama.cpp. Relay does not install a model.
3. Choose **Plan** and ask “Where is input validated? Read the implementation and outline a regression test.” Inspect the requested files before approving.
4. Switch Plan off and ask for the change. Review the diff. **Changes → Review undo** proposes a reverse edit for eligible files.
5. To run tests on a trusted checkout, enable host command requests in Settings. Type `/run cargo test`, inspect the arguments and approve once. Use a JSON array for arguments containing spaces, for example `/run ["node","test suite.js"]`.

**Approved commands run with your OS privileges.** A test script can read other files, start background processes or use the network. Use a disposable VM for unfamiliar code. Local-only mode restricts Relay's own inference endpoints. It cannot confine other programs.

## Models

| Adapter | Setup |
| --- | --- |
| Ollama, LM Studio, llama.cpp | OpenAI-compatible streaming endpoints on 127.0.0.1 ports 11434, 1234 and 8080 |
| OpenAI, Anthropic, DeepSeek, Gemini | Disable local-only mode and save a key in the OS credential store or set the matching environment variable |
| Codex CLI, Claude Code CLI | Optional experimental adapters for trusted native executables on PATH. Configure authentication separately. Responses arrive on completion. |

Remote API environment variables are `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY` and `GEMINI_API_KEY`. Environment keys take priority. Model availability, pricing and tool reliability depend on the provider. Remote tasks can transmit file names, AGENTS.md, recent messages and tool results. Start a separate thread before switching providers if history must stay private.

## Workspace

- **Ctrl+N** starts a thread. **Ctrl+K** searches thread titles and project paths. **Ctrl+B** toggles the sidebar. **Ctrl+J** toggles command history.
- Mention a path with **@**. The mention inserts a reference. The agent still needs approval to read its contents.
- Pin or fork a thread. A fork shares the working folder. Use **Local → Create detached worktree** to prepare a Git command for a separate checkout, then open that folder.
- Inspect model output, file reads, proposed replacements and exit status. The command panel runs individual programs without a shell or interactive terminal.
- The four built-in skills insert editable prompts. Editing a prompt does not grant it permissions.

## Development

```powershell
npm run check
npm run build
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --features custom-protocol
```

The scenario suite uses scripted model replies over loopback and real temporary files and processes. It requires Git and Node, with no API keys. The screenshots above show the frontend rendered in Chromium. See [architecture](ARCHITECTURE.md), [product scope](PRODUCT_SPEC.md), [extension design](PLUGIN_SYSTEM.md) and [third-party notices](THIRD_PARTY_NOTICES.md).
