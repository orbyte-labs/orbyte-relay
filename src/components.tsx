import Markdown from "react-markdown";
import { useState, useEffect, type ReactNode } from "react";
import { Runtimes } from "./context";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { diffLines } from "diff";
import {
  Copy,
  X,
  ShieldCheck,
  TriangleAlert,
  TerminalSquare,
  FilePenLine,
  BookOpen,
  Check,
} from "lucide-react";

export const models: Record<string, string> = {
  Ollama: "qwen2.5-coder:7b",
  "LM Studio": "local-model",
  "llama.cpp": "local-model",
  "Codex CLI": "default",
  "Claude Code CLI": "default",
  OpenAI: "gpt-4.1-mini",
  Anthropic: "claude-sonnet-4-6",
  DeepSeek: "deepseek-chat",
  Gemini: "gemini-2.5-flash",
};
export const remote = (id: string) =>
  !["Ollama", "LM Studio", "llama.cpp"].includes(id);
export type Entry = { kind: string; text: string; detail?: string };
export type Config = {
  provider: string;
  model: string;
  local: boolean;
  commands: boolean;
};
export type Approval = {
  id: string;
  action: {
    tool: "read" | "search" | "write" | "run";
    query?: string;
    args?: string[];
    path?: string;
    content?: string;
  };
  before?: string;
};
export function Dialog({
  title,
  children,
  close,
}: {
  title: string;
  children: ReactNode;
  close: () => void;
}) {
  return (
    <div className="shade">
      <section role="dialog" aria-modal="true" aria-label={title}>
        <header>
          <strong>{title}</strong>
          <button onClick={close} aria-label="Close">
            <X />
          </button>
        </header>
        {children}
      </section>
    </div>
  );
}
export function Settings({
  config,
  save,
  close,
}: {
  config: Config;
  save: (v: Config) => void;
  close: () => void;
}) {
  const [v, set] = useState(config),
    [key, setKey] = useState(""),
    [status, report] = useState("");
  const [tab, show] = useState<"Models" | "Sandbox">("Models");
  const [test, feedback] = useState("");
  const probe = async () => {
    feedback("Checking…");
    try {
      feedback(
        await invoke<string>("probe", {
          provider: v.provider,
          model: v.model,
          local: v.local,
        }),
      );
    } catch (e) {
      feedback(String(e));
    }
  };
  const update = (p: Partial<Config>) => set({ ...v, ...p });
  const change = (provider: string) => {
    setKey("");
    update({ provider, model: models[provider] });
  };
  const check = async (value?: string) => {
    try {
      const yes = await invoke("credential", { provider: v.provider, value });
      report(yes ? "Key available" : "No key configured");
      setKey("");
    } catch (e) {
      report(String(e));
    }
  };
  useEffect(() => {
    report("");
    feedback("");
    if (isTauri() && remote(v.provider) && !v.provider.endsWith("CLI"))
      void check();
  }, [v.provider]);
  return (
    <Dialog title="Relay settings" close={close}>
      <div className="tabs">
        {(["Models", "Sandbox"] as const).map((name) => (
          <button
            key={name}
            className={tab === name ? "selected" : ""}
            onClick={() => show(name)}
          >
            {name}
          </button>
        ))}
      </div>
      {!isTauri() && (
        <p className="warning">
          Desktop settings preview. Open Relay Desktop to connect a provider or
          use Docker. API keys cannot be entered in the browser.
        </p>
      )}
      {tab === "Models" ? (
        <>
          <label className="toggle">
            <ShieldCheck />
            Local-only mode
            <input
              type="checkbox"
              checked={v.local}
              onChange={(e) =>
                update({
                  local: e.target.checked,
                  ...(e.target.checked && remote(v.provider)
                    ? { provider: "Ollama", model: models.Ollama }
                    : {}),
                })
              }
            />
          </label>
          <p>
            Block remote tools and restrict Relay to loopback model servers.
            Choose a trusted local model and server. They may have their own
            cloud features.
          </p>
          <div className="fields">
            <label>
              Provider
              <select
                value={v.provider}
                onChange={(e) => change(e.target.value)}
              >
                {Object.keys(models).map((m) => (
                  <option disabled={v.local && remote(m)} key={m}>
                    {m}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Model ID
              <input
                value={v.model}
                onChange={(e) => update({ model: e.target.value })}
              />
            </label>
          </div>
          {v.provider.endsWith("CLI") ? (
            <p className="warning">
              Requires a trusted {v.provider} executable on PATH and its own
              authentication. Sends task context and recent history to the CLI.
              Runs from a temporary directory with restricted tool flags. The
              CLI is an external program with your account privileges.
            </p>
          ) : remote(v.provider) ? (
            <>
              <p className="warning">
                Each task sends file names, AGENTS.md, task text, recent history
                and approved tool results to {v.provider}. Start a new session
                to avoid sharing earlier history.
              </p>
              <label>
                API key · {status}
                <input
                  type="password"
                  disabled={!isTauri()}
                  autoComplete="off"
                  placeholder="Paste a key or use the environment"
                  value={key}
                  onChange={(e) => setKey(e.target.value)}
                />
              </label>
              <div className="row">
                <button disabled={!isTauri()} onClick={() => check("")}>
                  Delete saved key
                </button>
                <button
                  disabled={!key.trim()}
                  onClick={() => check(key.trim())}
                >
                  Save to OS keychain
                </button>
              </div>
            </>
          ) : (
            <p>
              Use the exact model ID from your server on port{" "}
              {v.provider === "Ollama"
                ? 11434
                : v.provider === "LM Studio"
                  ? 1234
                  : 8080}
              .
            </p>
          )}
          <div className="row">
            <button
              disabled={
                !isTauri() || !!key || !v.model.trim() || test === "Checking…"
              }
              className="outline"
              onClick={probe}
            >
              Test connection
            </button>
            <small>{test}</small>
          </div>
          <p>
            Uses one short model request without project data. Provider charges
            may apply.
          </p>
        </>
      ) : (
        <>
          <label className="toggle">
            <TerminalSquare />
            Allow sandbox requests
            <input
              type="checkbox"
              checked={v.commands}
              onChange={(e) => update({ commands: e.target.checked })}
            />
          </label>
          <p>
            Each command, including live browser and remote MCP requests,
            requires review. No direct shell access. Enable this again after
            changing threads.
          </p>
          <Runtimes />
        </>
      )}
      <footer>
        <button onClick={close}>Cancel</button>
        <button
          className="primary"
          disabled={!v.model.trim()}
          onClick={() => save(v)}
        >
          Apply settings
        </button>
      </footer>
    </Dialog>
  );
}
export function Diff({ before, after }: { before: string; after: string }) {
  const parts = diffLines(before, after, { timeout: 150, maxEditLength: 3000 });
  return (
    <pre className="diff">
      {parts ? (
        parts.map((p, i) => (
          <span
            key={i}
            className={p.added ? "added" : p.removed ? "deleted" : ""}
          >
            {p.value.replace(
              /^./gm,
              (c) => (p.added ? "+ " : p.removed ? "- " : "  ") + c,
            )}
          </span>
        ))
      ) : (
        <>
          Before{"\n"}
          {before}
          {"\n"}After{"\n"}
          {after}
        </>
      )}
    </pre>
  );
}
export function RecordView({
  e,
  expanded = false,
}: {
  e: Entry;
  expanded?: boolean;
}) {
  const [copied, copy] = useState(false);
  if (e.kind === "agent")
    return (
      <div className="reply">
        <Markdown
          skipHtml
          components={{
            img: () => null,
            a: ({ children }) => <span>{children}</span>,
          }}
        >
          {e.text}
        </Markdown>
        <button
          title="Copy response"
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(e.text);
              copy(true);
              setTimeout(() => copy(false), 1600);
            } catch {
              copy(false);
            }
          }}
        >
          {copied ? <Check /> : <Copy />}
        </button>
      </div>
    );

  if (e.kind === "agent" || e.kind === "user" || e.kind === "error")
    return (
      <article className={e.kind}>
        <b>
          {e.kind === "agent" ? "Relay" : e.kind === "user" ? "You" : "Stopped"}
        </b>
        <div>{e.text}</div>
      </article>
    );
  let patch;
  if (e.kind === "write" && e.detail) {
    try {
      patch = JSON.parse(e.detail);
    } catch {
      patch = null;
    }
  }
  return (
    <details open={expanded || undefined}>
      <summary>
        {e.kind === "write" ? (
          <FilePenLine />
        ) : e.kind === "read" ? (
          <BookOpen />
        ) : (
          <TerminalSquare />
        )}
        {e.kind} · {e.text}
      </summary>
      {patch ? <Diff {...patch} /> : <pre>{e.detail}</pre>}
    </details>
  );
}
export function Review({
  request: r,
  answer,
  provider,
}: {
  request: Approval;
  answer: (yes: boolean) => void;
  provider: string;
}) {
  const a = r.action;
  return (
    <Dialog
      title={
        "Review " +
        (a.tool === "run"
          ? "command"
          : a.tool === "read" || a.tool === "search"
            ? "file access"
            : "edit")
      }
      close={() => answer(false)}
    >
      <h3>
        {a.path ||
          a.query ||
          (a.args?.[0] === "remote-mcp"
            ? "Connect to remote MCP"
            : a.args?.[0] === "live-browser"
              ? "Browse a live website"
              : "Run in the offline sandbox")}
      </h3>
      {a.tool === "run" ? (
        <>
          <p className="warning">
            <TriangleAlert />{" "}
            {["live-browser", "remote-mcp"].includes(a.args?.[0] ?? "")
              ? "Check the destination and all arguments. This sends data outside Relay."
              : "The program can read this snapshot. Its output may contain sensitive data. It cannot change the host checkout."}
          </p>
          <pre>{JSON.stringify(a.args, null, 2)}</pre>
          <pre>{r.before}</pre>
        </>
      ) : a.tool === "write" ? (
        <Diff before={r.before ?? ""} after={a.content!} />
      ) : (
        <pre>{r.before}</pre>
      )}
      <p>
        Results are stored in local history and may be shared with {provider}.
      </p>
      <footer>
        <button onClick={() => answer(false)}>Deny & stop</button>
        <button className="primary" onClick={() => answer(true)}>
          <Check />
          Approve once
        </button>
      </footer>
    </Dialog>
  );
}
