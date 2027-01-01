# Extension design

Relay supports compiled adapters and user-selected prompt files. It has no executable plugin ABI.

## Prompt skills

Copy [regression.relay.json](examples/skills/regression.relay.json). Keep exactly four fields. Use numeric `version` 1, a `name` of 1–60 characters, `mode` of `plan` or `agent`, and a nonempty `prompt` that does not begin with a slash command. Keep the whole JSON file under 16 KiB.

Import it in Skills and review the plain text. Inserting replaces the draft and selects the mode. It cannot send a task, install code or approve tools. Keep your file to reuse it. Treat shared prompts as untrusted instructions.

## Adding an adapter today

1. Register a provider ID, exact endpoint and optional credential variable in model.rs. Classify remote services explicitly. Keep redirects disabled and verify local-only denial.
2. Translate the request and completion events. Reject malformed, truncated and oversized responses. Add split-byte and termination tests.
3. Add the matching UI label and editable default model to components.tsx. Document disclosures and credentials.
4. Exercise a tool request and a refusal in scenarios.rs. Provider output can propose an Action but cannot create a decision token.

Built-in prompts live in main.tsx. New native actions require a strict serde schema, explicit policy including Plan behavior, a human-readable review, rejection and cancellation tests, and a bounded observation.

## Future extension host

Proposed packages declare a stable ID, API range, dependencies, executable digest, capabilities and explicit network origins. Resolve dependencies and signatures before activation. Separate discovery, enablement, invocation, cancellation and removal. Untrusted extensions need OS isolation, capability-scoped IPC, output limits and revocation. MCP tools will use the same review policy as native actions. An extension must never return an approval or acquire an ambient project handle. No marketplace or signature service is required to run the desktop application.
