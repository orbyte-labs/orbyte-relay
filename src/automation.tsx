import { Computer } from "./computer";
import { Monitor } from "lucide-react";
import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  CalendarClock,
  Globe,
  GitFork,
  Plug,
  ArrowLeft,
  Plus,
  FlaskConical,
  FileSearch,
  Terminal,
  ChevronRight,
  Clock3,
} from "lucide-react";
import { remote, type Config } from "./components";

const tabs = {
  Schedules: CalendarClock,
  Worktrees: GitFork,
  MCP: Plug,
  Browser: Globe,
  Computer: Monitor,
};
export type Tab = keyof typeof tabs;
type Job = {
  id: string;
  interval: number;
  status: string;
  due: number;
  last?: number;
  result: string;
  enabled: boolean;
  task:
    | { kind: "check"; args: string[] }
    | {
        kind: "review";
        model: string;
        provider: string;
        path: string;
        prompt: string;
      };
};
const when = (n: number) => new Date(n * 1000).toLocaleString();
const demo = [
  ["fill", "#units", "3"],
  ["click", "#calculate"],
  ["expect", "#total", "36"],
];
export function Automation({
  initialTab,
  id,
  root,
  config,
  close,
  insert,
  refresh,
}: {
  initialTab: Tab;
  id?: string;
  root?: string;
  config: Config;
  close: () => void;
  insert: (task: string) => void;
  refresh: () => void;
}) {
  const [tab, set] = useState<Tab>(initialTab),
    [jobs, list] = useState<Job[]>([]),
    [error, fail] = useState(""),
    [busy, lock] = useState(false),
    [note, notify] = useState("");
  const [check, command] = useState('["node","check.js"]'),
    [review, mode] = useState(false),
    [consent, allow] = useState(false),
    [tree, trust] = useState(false);
  const [entry, file] = useState("server.cjs"),
    [tool, name] = useState(""),
    [args, params] = useState("{}"),
    [page, url] = useState("index.html"),
    [steps, script] = useState(demo);
  const [online, connect] = useState(false),
    [site, visit] = useState("https://example.com/"),
    [endpoint, server] = useState("https://learn.microsoft.com/api/mcp"),
    [token, key] = useState(""),
    [background, enable] = useState(false);
  const address = tab === "Browser" ? site : endpoint;
  const [creating, create] = useState(false),
    [instructions, guide] = useState(""),
    [interval, repeat] = useState("86400");
  function start(cmd: string[], seconds: string, prompt = "") {
    command(JSON.stringify(cmd));
    connect(false);
    key("");
    mode(!!prompt);
    guide(prompt);
    repeat(seconds);
    allow(false);
    fail("");
    notify("");
    create(true);
    set("Schedules");
  }
  const [engine, chooseEngine] = useState("browser");
  const active = isTauri() && !!id;
  const reload = async () => {
    if (active) {
      list(await invoke<Job[]>("schedules", { id }));
      enable(await invoke<boolean>("background_status"));
    }
  };
  useEffect(() => {
    if (!active) return;
    let live = true;
    const poll = () => {
      if (live) void reload().catch((e) => fail(String(e)));
    };
    poll();
    const timer = setInterval(poll, 5000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [id]);
  const attempt = async (fn: () => Promise<void>) => {
    lock(true);
    fail("");
    notify("");
    try {
      await fn();
      await reload();
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  };
  const update = (id: string, action: string) =>
    attempt(async () => {
      await invoke("manage_schedule", { id, action });
    });
  function build(schedule: boolean) {
    try {
      let result: string[];
      if (tab === "Browser") {
        const items = steps;
        if (
          !Array.isArray(items) ||
          items.length > 20 ||
          items.some(
            (s) =>
              !Array.isArray(s) ||
              !s[1]?.trim() ||
              (s[0] === "expect" && !s[2]) ||
              !s.every((x: unknown) => typeof x === "string") ||
              !(["click", "wait", "type", "scroll", "press"].includes(s[0])
                ? s.length === 2
                : ["fill", "expect", "point"].includes(s[0]) && s.length === 3),
          )
        )
          throw Error(
            "Provide a CSS selector for each step and text for each expectation.",
          );
        result = [engine, page, JSON.stringify(items)];
      } else {
        if (tool.trim()) {
          const data = JSON.parse(args);
          if (!data || typeof data !== "object" || Array.isArray(data))
            throw Error("Arguments must be a JSON object.");
          result = ["mcp", entry, "call", tool.trim(), JSON.stringify(data)];
        } else result = ["mcp", entry, "list"];
      }
      if (online) {
        if (schedule) throw Error("Online tools need interactive approval.");
        let target: URL;
        try {
          target = new URL(address);
        } catch {
          throw Error("Enter a public HTTPS URL.");
        }
        if (
          target.protocol !== "https:" ||
          target.username ||
          target.password ||
          target.port ||
          target.hash ||
          (tab === "MCP" && target.search)
        )
          throw Error(
            "Use HTTPS without credentials, custom ports, MCP queries or fragments.",
          );
        result[0] = tab === "Browser" ? "live-browser" : "remote-mcp";
        result[1] = target.href;
      }
      if (result.some((a) => !a || a.length > 2048))
        throw Error(
          "Provide an entry and keep each argument within 2,048 characters.",
        );
      if (schedule) {
        start(result, "0");
        set("Schedules");
        mode(false);
        allow(false);
        fail("");
      } else insert("/run " + JSON.stringify(result));
    } catch (e) {
      fail(String(e));
    }
  }
  return (
    <div className="library">
      <header data-tauri-drag-region>
        <button aria-label="Back to thread" onClick={close}>
          <ArrowLeft />
        </button>
        Automations
      </header>
      <div className="libraryBody">
        <div className="libraryHead">
          <h1>Automations</h1>
          <div className="spacer" />
          <button
            className="primary"
            onClick={() => start(["node", "check.js"], "0")}
          >
            <Plus />
            New automation
          </button>
        </div>
        <p>
          Run checks on a schedule, connect tools or start a parallel workspace.
        </p>
        <div className="automation" onChange={() => fail("")}>
          <nav>
            {(Object.keys(tabs) as Tab[]).map((t) => {
              const Icon = tabs[t];
              return (
                <button
                  key={t}
                  aria-pressed={t === tab}
                  onClick={() => {
                    if (online && tab === "Browser") script(demo);
                    connect(false);
                    key("");
                    create(false);
                    set(t);
                    fail("");
                    notify("");
                    allow(false);
                    trust(false);
                  }}
                >
                  <Icon />
                  {t}
                </button>
              );
            })}
          </nav>
          {!active && (
            <p>
              Open a project in Relay Desktop to run automations. You can
              prepare tool commands here.
            </p>
          )}
          {tab === "Schedules" ? (
            <>
              {creating ? (
                <div className="createJob">
                  <div className="row">
                    <button
                      onClick={() => create(false)}
                      aria-label="Back to schedules"
                    >
                      <ArrowLeft />
                    </button>
                    <h2>New automation</h2>
                  </div>
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      const data = new FormData(e.currentTarget);
                      void attempt(async () => {
                        const task = review
                          ? {
                              kind: "review",
                              provider: config.provider,
                              model: config.model,
                              path: data.get("path"),
                              prompt: data.get("prompt"),
                            }
                          : { kind: "check", args: JSON.parse(check) };
                        if (
                          !review &&
                          (!Array.isArray(task.args) ||
                            !task.args.length ||
                            !task.args.every(
                              (v: unknown) => typeof v === "string",
                            ))
                        )
                          throw Error("Use a JSON array of arguments.");
                        const due = data.get("due")
                          ? Math.floor(
                              new Date(String(data.get("due"))).getTime() /
                                1000,
                            )
                          : Math.floor(Date.now() / 1000);
                        await invoke("add_schedule", {
                          id,
                          task,
                          due,
                          interval: Number(data.get("interval")),
                        });
                        allow(false);
                        create(false);
                        notify("Scheduled for " + when(due));
                      });
                    }}
                    onChange={() => allow(false)}
                  >
                    <label>
                      Task
                      <select
                        value={review ? "review" : "check"}
                        onChange={(e) => mode(e.target.value === "review")}
                      >
                        <option value="check">Offline sandbox check</option>
                        <option
                          value="review"
                          disabled={remote(config.provider)}
                        >
                          Local model review
                        </option>
                      </select>
                    </label>
                    {review ? (
                      <>
                        <p>
                          {config.provider} · {config.model} · report only, no
                          tools
                        </p>
                        <label>
                          Project file
                          <input
                            name="path"
                            required
                            placeholder="src/index.ts"
                          />
                        </label>
                        <label>
                          Instructions
                          <textarea
                            required
                            name="prompt"
                            value={instructions}
                            onChange={(e) => guide(e.target.value)}
                            maxLength={4000}
                          />
                        </label>
                      </>
                    ) : (
                      <div className="commandEditor">
                        <label>Program and arguments</label>
                        {(() => {
                          try {
                            const args: string[] = JSON.parse(check);
                            if (
                              !Array.isArray(args) ||
                              !args.every((t) => typeof t === "string")
                            )
                              throw Error();
                            return (
                              <div className="argv">
                                {args.map((arg, i) => (
                                  <div key={i}>
                                    <input
                                      aria-label={
                                        i === 0 ? "Program" : "Argument " + i
                                      }
                                      value={arg}
                                      onChange={(e) =>
                                        command(
                                          JSON.stringify(
                                            args.map((v, j) =>
                                              i === j ? e.target.value : v,
                                            ),
                                          ),
                                        )
                                      }
                                    />
                                    {i > 0 && (
                                      <button
                                        type="button"
                                        aria-label={"Remove argument " + i}
                                        onClick={() => {
                                          allow(false);
                                          command(
                                            JSON.stringify(
                                              args.filter((_, j) => j !== i),
                                            ),
                                          );
                                        }}
                                      >
                                        ×
                                      </button>
                                    )}
                                  </div>
                                ))}
                                <button
                                  type="button"
                                  onClick={() => {
                                    allow(false);
                                    command(JSON.stringify([...args, ""]));
                                  }}
                                >
                                  <Plus />
                                  Argument
                                </button>
                              </div>
                            );
                          } catch {
                            return <p>Check your JSON below.</p>;
                          }
                        })()}
                        <details>
                          <summary>Advanced JSON</summary>
                          <label>
                            Command arguments
                            <textarea
                              value={check}
                              required
                              onChange={(e) => command(e.target.value)}
                            />
                          </label>
                        </details>
                      </div>
                    )}
                    <div className="timing">
                      <label>
                        First run · blank for now
                        <input type="datetime-local" name="due" />
                      </label>
                      <label>
                        Repeat
                        <select
                          name="interval"
                          value={interval}
                          onChange={(e) => repeat(e.target.value)}
                        >
                          <option value="0">Once</option>
                          <option value="900">Every 15 minutes</option>
                          <option value="3600">Hourly</option>
                          <option value="86400">Every 24 hours</option>
                          <option value="604800">Weekly</option>
                        </select>
                      </label>
                    </div>
                    <p>
                      Missed runs coalesce on startup. The latest report stays
                      on this device.
                    </p>
                    <label className="consent">
                      <input
                        type="checkbox"
                        required
                        checked={consent}
                        onChange={(e) => {
                          e.stopPropagation();
                          allow(e.target.checked);
                        }}
                      />
                      I authorize unattended{" "}
                      {review
                        ? "review of this file by the local model"
                        : "execution on future snapshots of this project"}
                      .
                    </label>
                    <footer>
                      <button
                        className="primary"
                        disabled={!active || !consent || busy}
                      >
                        Schedule
                      </button>
                    </footer>
                  </form>
                </div>
              ) : (
                <>
                  <div className="libraryGroup">
                    <h2>Start from a template</h2>
                    <div className="libraryGrid">
                      {[
                        {
                          icon: FlaskConical,
                          name: "Run project tests",
                          text: "Run npm test in an offline snapshot every 24 hours.",
                          cmd: ["npm", "test"],
                          seconds: "86400",
                        },
                        {
                          icon: Terminal,
                          name: "Check a script",
                          text: "Run a Node.js project check once or on a recurring schedule.",
                          cmd: ["node", "check.js"],
                          seconds: "3600",
                        },
                        {
                          icon: FileSearch,
                          name: "Review a file",
                          text: "Ask your local model for a weekly report on bugs and missing tests.",
                          cmd: [],
                          seconds: "604800",
                          prompt:
                            "Review this file for likely regressions and missing tests. Include specific examples and suggested fixes.",
                        },
                        {
                          icon: Globe,
                          name: "Test a web page",
                          text: "Build a sequence of browser actions and assertions for a local page.",
                          cmd: [],
                          seconds: "0",
                        },
                      ].map(
                        (
                          { icon: Icon, name, text, cmd, seconds, prompt },
                          i,
                        ) => (
                          <button
                            key={name}
                            className="libraryItem"
                            onClick={() => {
                              if (i === 3) {
                                set("Browser");
                                return;
                              }
                              if (prompt && remote(config.provider)) {
                                fail(
                                  "Choose a local model in Models to schedule reviews.",
                                );
                                return;
                              }
                              start(cmd, seconds, prompt);
                            }}
                          >
                            <i className={"glyph tone" + i}>
                              <Icon />
                            </i>
                            <div>
                              <strong>{name}</strong>
                              <p>{text}</p>
                            </div>
                            <ChevronRight />
                          </button>
                        ),
                      )}
                    </div>
                  </div>
                  <div className="libraryGroup">
                    <h2>
                      Your automations <small>{jobs.length}</small>
                    </h2>
                    {!jobs.length && (
                      <div className="emptyJobs">
                        <Clock3 />
                        <div>
                          <strong>No scheduled runs</strong>
                          <p>
                            Choose a template or create an automation for this
                            thread.
                          </p>
                        </div>
                      </div>
                    )}
                    {jobs.map((j) => (
                      <section key={j.id}>
                        <b>{j.status}</b> ·{" "}
                        {j.enabled ? "Next " + when(j.due) : "Inactive"}
                        {j.last && (
                          <small> · Last started {when(j.last)}</small>
                        )}
                        <pre>
                          {j.task.kind === "check"
                            ? JSON.stringify(j.task.args)
                            : j.task.path + " · " + j.task.prompt}
                        </pre>
                        {j.result && (
                          <details>
                            <summary>Last report</summary>
                            <pre>{j.result}</pre>
                          </details>
                        )}
                        <div className="jobactions">
                          {j.status !== "Running" && (
                            <button
                              disabled={busy}
                              onClick={() => update(j.id, "run")}
                            >
                              Run now
                            </button>
                          )}
                          {(j.interval > 0 ||
                            j.enabled ||
                            j.status === "Running") && (
                            <button
                              disabled={busy}
                              onClick={() =>
                                update(
                                  j.id,
                                  j.enabled || j.status === "Running"
                                    ? "pause"
                                    : "resume",
                                )
                              }
                            >
                              {j.enabled || j.status === "Running"
                                ? "Pause"
                                : "Resume"}
                            </button>
                          )}
                          <button
                            disabled={busy}
                            onClick={() => update(j.id, "delete")}
                          >
                            Remove
                          </button>
                        </div>
                      </section>
                    ))}
                  </div>
                  <div className="workerSetting">
                    {" "}
                    <label className="consent">
                      <input
                        type="checkbox"
                        checked={background}
                        disabled={!active || busy}
                        onChange={(e) => {
                          const enabled = e.target.checked;
                          void attempt(async () => {
                            await invoke("set_background", { enabled });
                            enable(enabled);
                          });
                        }}
                      />
                      Run schedules after closing Relay
                    </label>
                    <p>
                      Applies to all projects. A local worker runs until you
                      sign out or turn this off. Open Relay once after
                      restarting. Running jobs may finish.
                    </p>
                  </div>
                </>
              )}
            </>
          ) : tab === "Computer" ? (
            <Computer insert={insert} />
          ) : tab === "Worktrees" ? (
            <>
              <h3>Run a parallel agent</h3>
              <p>
                Create a detached Git worktree at HEAD in Relay’s local data
                folder. A separate window opens with independent approvals.
                Uncommitted files stay here.
              </p>
              <pre>{root ?? "Select a Git project"}</pre>
              <p>
                Git runs on this computer. Only use trusted checkouts. Worktrees
                remain on disk when threads close. Commit or copy your changes
                before removing a worktree with Git.
              </p>
              <label className="consent">
                <input
                  type="checkbox"
                  checked={tree}
                  onChange={(e) => trust(e.target.checked)}
                />
                I trust this repository and authorize Git to create a worktree.
              </label>
              <footer>
                <button
                  disabled={!active || busy}
                  onClick={() =>
                    attempt(async () => {
                      await invoke("open_window", { id });
                    })
                  }
                >
                  Open thread in window
                </button>
                <button
                  className="primary"
                  disabled={!active || busy || !tree}
                  onClick={() =>
                    attempt(async () => {
                      const path = await invoke<string>("new_worktree", { id });
                      refresh();
                      trust(false);
                      notify("Created " + path);
                    })
                  }
                >
                  Create worktree
                </button>
              </footer>
            </>
          ) : (
            <>
              <nav>
                {[false, true].map((value) => (
                  <button
                    key={String(value)}
                    aria-pressed={online === value}
                    onClick={() => {
                      if (value === online) return;
                      connect(value);
                      key("");
                      fail("");
                      notify("");
                      if (tab === "Browser")
                        script(
                          value
                            ? [["expect", "p", "documentation examples"]]
                            : demo,
                        );
                    }}
                  >
                    {value
                      ? tab === "MCP"
                        ? "Remote HTTPS"
                        : "Live website"
                      : tab === "MCP"
                        ? "Local stdio"
                        : "Project page"}
                  </button>
                ))}
              </nav>
              {online && (
                <>
                  <label>
                    {tab === "MCP" ? "Server URL" : "Page URL"}
                    <input
                      type="url"
                      value={address}
                      onChange={(e) => {
                        key("");
                        notify("");
                        (tab === "MCP" ? server : visit)(e.target.value);
                      }}
                    />
                  </label>
                  <p>
                    Public HTTPS only. Turn off Local only and enable sandbox
                    requests. Review every request before sending. Use test data
                    only. URLs, arguments and results appear in history.
                  </p>
                  {tab === "MCP" ? (
                    <>
                      <label>
                        Bearer token (optional)
                        <input
                          type="password"
                          autoComplete="off"
                          disabled={!active || busy}
                          value={token}
                          onChange={(e) => key(e.target.value)}
                        />
                      </label>
                      <footer>
                        {[false, true].map((save) => (
                          <button
                            key={String(save)}
                            disabled={!active || busy || (save && !token)}
                            onClick={() =>
                              attempt(async () => {
                                await invoke("mcp_key", {
                                  endpoint,
                                  token: save ? token : null,
                                });
                                key("");
                                notify(
                                  save
                                    ? "Saved in the system credential store for this URL."
                                    : "Removed token for this URL.",
                                );
                              })
                            }
                          >
                            {save ? "Save token" : "Remove token"}
                          </button>
                        ))}
                      </footer>
                      <p>
                        Leave the tool blank to discover tools. Calls use the
                        saved token for this exact URL and can change remote
                        data.
                      </p>
                    </>
                  ) : (
                    <p>
                      Fresh Chromium session. Only GET requests to the same
                      origin are allowed. Redirects, sign-in and external assets
                      are blocked. Install Browser under Settings → Sandbox.
                    </p>
                  )}
                </>
              )}
              {tab === "MCP" ? (
                <>
                  {!online && (
                    <>
                      {" "}
                      <p>
                        Run a project Node MCP server over stdio in an offline
                        container. Leave the tool blank to discover tools. Each
                        call starts a fresh server.
                      </p>
                      <label>
                        Server entry
                        <input
                          value={entry}
                          onChange={(e) => file(e.target.value)}
                        />
                      </label>
                    </>
                  )}{" "}
                  <label>
                    Tool name
                    <input
                      placeholder="List tools"
                      value={tool}
                      onChange={(e) => name(e.target.value)}
                    />
                  </label>
                  {tool && (
                    <label>
                      JSON arguments
                      <textarea
                        value={args}
                        onChange={(e) => params(e.target.value)}
                      />
                    </label>
                  )}
                </>
              ) : (
                <>
                  {!online && (
                    <>
                      {" "}
                      <p>
                        Test a static page in disposable Chromium. Steps accept
                        click or wait with a CSS selector, and fill or expect
                        with a selector and value.
                      </p>
                      <label>
                        Browser engine
                        <select
                          value={engine}
                          onChange={(e) => chooseEngine(e.target.value)}
                        >
                          <option value="browser">Chromium · DevTools</option>
                          <option value="playwright">
                            Playwright · Chromium
                          </option>
                        </select>
                      </label>
                      {engine === "playwright" && (
                        <p>
                          Install Browser first, then Playwright in Settings →
                          Sandbox. Uses auto-waiting and checks for page errors.
                        </p>
                      )}
                      <label>
                        HTML entry
                        <input
                          value={page}
                          onChange={(e) => url(e.target.value)}
                        />
                      </label>
                    </>
                  )}{" "}
                  <div className="steps">
                    <strong>Computer use · 1280 × 720</strong>
                    <p>
                      Mouse and keyboard actions stay inside disposable
                      Chromium. Use Tab, Enter, Space, Escape, Backspace,
                      ArrowUp or ArrowDown. Reports include control coordinates.
                    </p>
                    {steps.map(([op, selector, text], index) => {
                      const change = (...next: string[]) =>
                        script(
                          steps.map((row, i) => (i === index ? next : row)),
                        );
                      return (
                        <div className="step" key={index}>
                          <span>{index + 1}</span>
                          <select
                            aria-label={"Action " + (index + 1)}
                            value={op}
                            onChange={(e) => {
                              const v = e.target.value;
                              if (["fill", "expect", "point"].includes(v))
                                change(v, selector, text ?? "");
                              else change(v, selector);
                            }}
                          >
                            <option value="click">Click</option>
                            <option value="point">Click XY</option>
                            <option value="press">Press key</option>
                            <option value="type">Type</option>
                            <option value="scroll">Scroll</option>
                            <option value="fill">Fill</option>
                            <option value="wait">Wait for</option>
                            <option value="expect">Expect</option>
                          </select>
                          <input
                            aria-label={"Selector " + (index + 1)}
                            placeholder={
                              op === "point"
                                ? "X · 0–1279"
                                : op === "type"
                                  ? "Text"
                                  : op === "press"
                                    ? "Enter, Tab, Space…"
                                    : op === "scroll"
                                      ? "Pixels ±3000"
                                      : "CSS selector"
                            }
                            value={selector}
                            onChange={(e) =>
                              change(
                                op,
                                e.target.value,
                                ...(text === undefined ? [] : [text]),
                              )
                            }
                          />
                          {text !== undefined && (
                            <input
                              aria-label={"Value " + (index + 1)}
                              placeholder={
                                op === "point"
                                  ? "Y · 0–719"
                                  : op === "expect"
                                    ? "Expected text"
                                    : "Value"
                              }
                              value={text}
                              onChange={(e) =>
                                change(op, selector, e.target.value)
                              }
                            />
                          )}
                          <button
                            aria-label={"Remove step " + (index + 1)}
                            onClick={() => {
                              fail("");
                              script(steps.filter((_, i) => i !== index));
                            }}
                          >
                            ×
                          </button>
                        </div>
                      );
                    })}
                    <button
                      disabled={steps.length >= 20}
                      onClick={() => script([...steps, ["click", ""]])}
                    >
                      + Add step
                    </button>
                  </div>
                </>
              )}
              {!online && (
                <p>
                  Try examples/automation. Install{" "}
                  {tab === "MCP" ? "Node" : "Browser"} under Settings → Sandbox.
                  Only use test data. Arguments and results appear in history.
                </p>
              )}
              <footer>
                {!online && (
                  <button onClick={() => build(true)}>Use in schedule</button>
                )}
                <button className="primary" onClick={() => build(false)}>
                  Add to composer
                </button>
              </footer>
            </>
          )}
          {note && <p role="status">{note}</p>}
          {error && (
            <p className="warning" role="alert">
              {error}
            </p>
          )}
        </div>
      </div>
    </div>
  );
}
