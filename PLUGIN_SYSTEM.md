# Extension design

Relay supports compiled adapters and user-selected prompt files. It has no executable plugin ABI.

## Prompt skills

Copy [regression.relay.json](examples/skills/regression.relay.json). Keep exactly four fields. Use numeric `version` 1, a `name` of 1–60 characters, `mode` of `plan` or `agent`, and a nonempty `prompt` that does not begin with a slash command. Keep the whole JSON file under 16 KiB.

Import it in Skills and review the plain text. Inserting replaces the draft and selects the mode. It cannot send a task, install code or approve tools. Save a copy to the device or export JSON. Saved skills are plain text in the webview profile. Never include secrets. Treat shared prompts as untrusted instructions.

The editor also accepts plain text, .txt files and a single SKILL.md with a simple name in front matter. Relay imports only the name and prompt body in Plan mode. Scripts, permissions, tools, metadata and associated files do not load. The curated collection contains original Relay prompts inspired by [OpenAI skills](https://github.com/openai/skills), [Anthropic skills](https://github.com/anthropics/skills), [Vercel agent skills](https://github.com/vercel-labs/agent-skills) and [Superpowers](https://github.com/obra/superpowers). Inspect the source reference in each prompt.

## Adding an adapter today

1. Register a provider ID, exact endpoint and optional credential variable in model.rs. Classify remote services explicitly. Keep redirects disabled and verify local-only denial.
2. Translate the request and completion events. Reject malformed, truncated and oversized responses. Add split-byte and termination tests.
3. Add the matching UI label and editable default model to components.tsx. Document disclosures and credentials.
4. Exercise a tool request and a refusal in scenarios.rs. Provider output can propose an Action but cannot create a decision token.

Built-in prompts live in main.tsx. New native actions require a strict serde schema, explicit policy including Plan behavior, a human-readable review, rejection and cancellation tests, and a bounded observation.

## MCP over HTTPS

The native client implements [Streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) POST requests, JSON and SSE responses, session IDs, version negotiation and best-effort session deletion. Each operation initializes a new session. Discovery is capped at eight pages and 128 tools. There is no OAuth flow, resumable stream, resource subscription or server-initiated client execution. See [security boundaries](SECURITY_MODEL.md).

## MCP stdio

The Node runner implements [MCP initialization](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle), the initialized notification, paginated tool discovery and explicit calls. A call starts a fresh connection and requires the name to appear in that connection’s tool list. Text and structured results are observations. This local runner has no client callbacks, client credentials, persistent state or external package installation.

Provide a project-relative .cjs, .mjs or .js server with dependencies bundled in the snapshot. Use the Automations dialog or send the following commands individually.

```text
/run ["mcp","server.cjs","list"]
/run ["mcp","server.cjs","call","subtotal","{\"price\":12,\"units\":3}"]
```

The server runs arbitrary code inside the command sandbox. Never include real credentials in arguments. Discovery has the same sandbox access as invocation.

## Future extension host

Proposed packages declare a stable ID, API range, dependencies, executable digest, capabilities and explicit network origins. Resolve dependencies and signatures before activation. Separate discovery, enablement, invocation, cancellation and removal. Untrusted extensions need OS isolation, capability-scoped IPC, output limits and revocation. Interactive MCP calls use the same command review as other sandbox tools. An extension must never return an approval or acquire an ambient project handle. No marketplace or signature service is required to run the desktop application.
