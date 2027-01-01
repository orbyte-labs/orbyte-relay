# Orbyte Relay

A local-first desktop workspace for making and reviewing code changes with an AI agent. Open a folder, choose a model, ask for a plan, and review each proposed action. No Orbyte account, telemetry service or hosted agent is required.

**Windows release candidate · Apache-2.0** • [Security model](SECURITY_MODEL.md) • [Roadmap](ROADMAP.md) • [Contributing](CONTRIBUTING.md)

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

## Fix your first bug

Open **examples/checkout** in Relay Desktop with **Ctrl+O**. It has one deliberate bug and no third-party dependencies. Try `/search subtotal` or `/read price.cjs` without a model. The browser preview supports local folder inspection only and forgets it on refresh.

1. In **Models**, enter the exact ID served by your local runtime. For a hosted model, turn off local-only mode, choose the provider and configure its credential. Use **Test connection**. A probe may incur provider charges.
2. Select **Plan**, attach `receipt.txt` with the paperclip and ask “Why does checkout report the wrong subtotal? Read the code and outline a regression test.” Inspect each read. Edit the plan before handing it to Agent.
3. Start Docker Desktop with Linux containers. In **Settings → Sandbox**, check Docker and download the pinned Node image. Enable command requests. In Agent mode set the verification command to `node check.cjs`.
4. Ask “Fix the subtotal in price.cjs only. Leave check.cjs unchanged.” Review the snapshot and test command. Check the final diff before allowing the write. Three boxes at twelve credits should total 36.
5. Run `/run node check.cjs` again or try **Changes → Review undo**. Local commands run in fresh offline containers. Installed dependencies and other container writes disappear between runs.

**Bring your own skill.** Open Skills and import [the regression planner](examples/skills/regression.relay.json). Inspect the prompt, insert it and adapt it. Share a small example through a [pull request](CONTRIBUTING.md). See the [format](PLUGIN_SYSTEM.md).

**Privacy.** A remote task can send attachments on every step. Review files for sensitive content. Relay accepts bounded text, PNG, JPEG and PDF inputs depending on the adapter. The sandbox only isolates project commands. Provider CLIs still run on the host. [Read the security model](SECURITY_MODEL.md) before using real projects.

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
- Use **Fork here** beside an observation to branch from that point. Both conversations share the working folder. For independent files, open a separate checkout.
- Under **Files**, open a UTF-8 file and choose **Edit file**. Review the diff. If you set a verification command, Relay tests the edited snapshot first.
- Use **Changes → Review rewind** or `/rewind` to reverse the last turn with writes. Relay checks all affected files before asking for approval. A new file, redacted checkpoint or later edit blocks the rewind.
- Send `/compact Fixed the parser. Next run the regression tests.` to start a fresh model context with your own note. The thread keeps its history locally. Project instructions and the file index are still included.
- **Task limits** sets 1–64 calls per task. The OpenAI and Anthropic API adapters also support a reported-token threshold. A response may exceed the threshold before Relay stops. Set billing limits at the provider.
- **Pause** waits at a model or action boundary. Resume continues in the same process. Cancel discards unapplied edits.
- Inspect model output, file reads, proposed replacements and exit status. The command panel runs individual programs as argument vectors in disposable containers.
- Skills insert editable prompts. Editing a prompt does not grant it permissions.

## Automations

Open [examples/automation](examples/automation) as the project in Relay Desktop. Start Docker in Linux mode. Install Node and Browser under **Settings → Sandbox**. The browser build downloads Alpine packages and can take several minutes. Enable sandbox commands for interactive checks.

| Workflow | Try it |
| --- | --- |
| MCP | Select **Automations → MCP**. Leave the tool field empty to discover tools in `server.cjs`. Send the command and review its snapshot. Then call `subtotal` with `{"price":12,"units":3}`. Expect 36. |
| Browser | Use the prefilled steps on `index.html`. Relay fills a quantity, clicks Calculate and checks the output in a disposable headless Chromium instance. Change the expectation to 37 to see a failure. |
| Schedules | Choose **Use in schedule** on either tool, inspect the arguments and authorize a one-off or recurring run. Open the original thread to see its latest report. Local model reviews accept a single project file and a prompt. |
| Worktrees | Open the root of a trusted Git checkout. Select **Automations → Worktrees** to create a detached checkout at HEAD in a new window. You can run separate tasks in up to four distinct folders, with independent approvals. |

Schedules use local time for the first run and fixed elapsed intervals thereafter. Enable **Automations → Schedules → Run schedules after closing Relay** to keep a per-user worker alive for all projects. This is off by default. Open Relay once after sign-in. Leave Docker or your local model server running. Disable the worker before upgrading or uninstalling. Missed intervals coalesce when Relay resumes. Pause or delete a schedule before changing the project’s trust level. The clock does not wake the machine or launch Relay.

### Online tools

Open a project, select Code, turn off **Local only** and enable sandbox requests. Choose one of the following in **Automations** and select **Add to composer**. Check the destination, send, then review the exact request. Remote tools cannot be scheduled or used as verification commands.

- **Browser → Live website** uses the installed Browser image and a fresh profile. Try `https://example.com/` and expect `documentation examples` in `p`. You can wait, click, fill and check text. Only same-origin HTTPS GET requests work. Use public test data. Sign-ins, redirects, external resources and POST forms are unsupported.
- **MCP → Remote HTTPS** connects over Streamable HTTP. Leave the tool blank for discovery. For the public Microsoft Learn endpoint, try `microsoft_docs_search` with `{"query":"Azure Functions"}`. Save an optional bearer token separately in the OS credential store. Remove it at the same URL. Never paste credentials into a task or URL. Servers can change data and return untrusted instructions.

Worktrees live in the app-local worktrees directory. To keep work, create a branch and commit changes in that checkout. Use `git worktree list` to find it and `git worktree remove <path>` once clean. Deleting a thread leaves files intact. Start a new thread in the original checkout for another parallel agent.

## Development

```powershell
npm run check
npm run build
npm run test:ui
python scripts/sbom.py
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --features custom-protocol
```

UI tests use Chrome locally. CI installs Playwright Chromium. For Docker tests install Node, Python, Git and Browser in Settings, then run `cargo test --locked -- --ignored --skip live_coding`. Run `cargo test --locked live_coding_ -- --ignored` for the two public internet probes above. The separate optional `live_coding` test sends a disposable project to an authenticated Codex CLI and can consume quota.

The scenario suite uses scripted model replies over loopback and real temporary files and processes. It requires Git and Node, with no API keys. The screenshots above show the frontend rendered in Chromium. See [architecture](ARCHITECTURE.md), [product scope](PRODUCT_SPEC.md), [extension design](PLUGIN_SYSTEM.md) and [third-party notices](THIRD_PARTY_NOTICES.md).
