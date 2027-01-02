import { Palette } from "./palette";
import { Command } from "lucide-react";
import { Voice } from "./voice";
import { Mic } from "lucide-react";
import { Automation, type Tab } from "./automation";
import { Skills, type Skill } from "./skill";
import { useState, useEffect, useRef } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { createRoot } from "react-dom/client";
import { previewInvoke, openFolder } from "./browser";
import { Attachments, Plan, readUpload, type Upload } from "./context";
import { invoke as nativeInvoke, Channel, isTauri } from "@tauri-apps/api/core";
import {
  Timer,
  FolderOpen,
  Minus,
  X,
  Pin,
  ArrowUp,
  FolderPlus,
  ShieldCheck,
  FileCode2,
  GitBranch,
  PanelRight,
  Square,
  Search,
  Paperclip,
  Bot,
  ClipboardCheck,
  ChevronDown,
  Trash2,
  RotateCw,
  SquarePen,
  Monitor,
  GitFork,
  ListChecks,
  BookOpen,
  Settings as Gear,
  ChevronRight,
  Terminal,
  Layers,
  Globe,
  PanelLeft,
  Sun,
  Moon,
  ArrowLeft,
} from "lucide-react";
import {
  models,
  Settings,
  Review,
  RecordView,
  remote,
  Dialog,
  type Config,
  type Approval,
  type Entry,
} from "./components";
import logo from "../logo.svg";
import "./style.css";
type Item = { id: string; root: string; title: string; status: string };
type Session = Item & Config & { events: Entry[] };
type Project = {
  name: string;
  root: string;
  files: string[];
  branch?: string;
  truncated: boolean;
};
const invoke = isTauri() ? nativeInvoke : previewInvoke;
const initial = {
  provider: "Ollama",
  model: "qwen2.5-coder:7b",
  commands: false,
  local: true,
};
const basename = (s: string) => s.split(/[\\/]/).pop();
function App() {
  const [items, list] = useState<Item[]>([]),
    [s, session] = useState<Session>(),
    [p, project] = useState<Project>(),
    [cfg, configure] = useState<Config>(initial);
  const [uploads, attach] = useState<Upload[]>([]),
    [verify, verifyWith] = useState(""),
    [drag, dragging] = useState(false);
  const folder = useRef<HTMLInputElement>(null),
    picker = useRef<HTMLInputElement>(null);
  const add = async (selected: File[]) => {
    try {
      if (selected.length + uploads.length > 6)
        throw Error("Up to six attachments");
      const next = [
        ...uploads,
        ...(await Promise.all(selected.map(readUpload))),
      ];
      if (next.reduce((n, a) => n + a.data.length, 0) > 8400000)
        throw Error("Select up to 6 MiB in total");
      attach(next);
      warn("");
    } catch (e) {
      warn(String(e));
    }
  };
  const [editor, setEditor] = useState<{
    path: string;
    before: string;
    after: string;
  }>();
  const [limits, showLimits] = useState(false),
    [steps, setSteps] = useState(16),
    [cap, setCap] = useState(0),
    [paused, setPaused] = useState(false);
  const metered = ["OpenAI", "Anthropic"].includes(cfg.provider);
  const [phase, progress] = useState(""),
    [draft, type] = useState(""),
    [stream, delta] = useState(""),
    [approval, review] = useState<Approval>(),
    [error, warn] = useState("");
  const [voice, speak] = useState(false);
  const [quick, palette] = useState(false),
    [initialSkill, previewSkill] = useState<Skill>(),
    [initialTab, chooseTab] = useState<Tab>("Schedules");
  const [automation, automate] = useState(false);
  const [requested, pickProvider] = useState<string>();
  const [settings, setup] = useState(false),
    [sidebar, side] = useState(true),
    [panel, pane] = useState(""),
    [file, view] = useState<{ path: string; text: string }>(),
    [search, filter] = useState(""),
    [query, find] = useState(""),
    [deleting, confirm] = useState(false);
  const [plan, setPlan] = useState(false),
    [skills, setSkills] = useState(false);
  const templates = [
    [
      "Explore codebase",
      "Read the entry points and explain how this project works. Identify dependencies and show which files to start with.",
    ],
    [
      "Review changes",
      "Review git diff for regressions and missing tests. Report findings with file names and severity. Do not edit files.",
    ],
    [
      "Fix failing tests",
      "Identify the test command, reproduce a failing test, propose a minimal fix, then rerun the test.",
    ],
    [
      "Write documentation",
      "Read the relevant source and propose a concise setup guide with working examples.",
    ],
  ];
  const [menu, setMenu] = useState(""),
    [pins, pin] = useState<string[]>(JSON.parse(localStorage.pinned ?? "[]"));
  const [light, theme] = useState(localStorage.theme === "light");
  const end = useRef<HTMLDivElement>(null),
    input = useRef<HTMLTextAreaElement>(null),
    lookup = useRef<HTMLInputElement>(null),
    current = useRef("");
  const busy = !!phase;
  const fail = (e: unknown) => warn(String(e));
  const refresh = async () => {
    try {
      list(await invoke<Item[]>("history"));
    } catch (e) {
      fail(e);
    }
  };
  const scan = async (id: string) => {
    try {
      const data = await invoke<Project>("inspect", { id });
      if (current.current === id) project(data);
    } catch (e) {
      fail(e);
    }
  };
  const load = async (method: string, id?: string, through?: number) => {
    if (busy) return;
    setMenu("");
    warn("");
    try {
      if (!isTauri() && method === "open") {
        folder.current?.click();
        return;
      }
      const item = await invoke<Session | null>(method, { id, through });
      if (!item) return;
      automate(false);
      setSkills(false);
      current.current = item.id;
      session(item);
      project(undefined);
      view(undefined);
      find("");
      pane("");
      if (s) {
        type("");
        attach([]);
        verifyWith("");
        setPlan(false);
      }
      if (method !== "open" || !s)
        configure(
          method === "open"
            ? cfg
            : {
                local: item.local,
                provider: item.provider,
                model: item.model,
                commands: false,
              },
        );
      else configure(initial);
      void refresh();
      await scan(item.id);
      input.current?.focus();
    } catch (e) {
      fail(e);
    }
  };
  useEffect(() => {
    void refresh();
    if (isTauri()) {
      const label = getCurrentWindow().label;
      if (label.startsWith("tree-")) void load("session", label.slice(5));
    }
  }, []);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [stream, s?.events.length, phase]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (quick) {
        if (e.key === "Escape") palette(false);
        return;
      }
      if (
        !busy &&
        !document.querySelector('[role="dialog"]') &&
        e.ctrlKey &&
        e.shiftKey &&
        e.key.toLowerCase() === "p"
      ) {
        e.preventDefault();
        setMenu("");
        palette(true);
        return;
      }
      if (e.key === "Escape") {
        if (voice) {
          speak(false);
          return;
        }
        if (settings) {
          setup(false);
          pickProvider(undefined);
        } else if (automation) automate(false);
        else if (editor) setEditor(undefined);
        else if (limits) showLimits(false);
        else if (menu) setMenu("");
        else if (skills) setSkills(false);
        else if (approval) void answer(false);
        else if (deleting) confirm(false);
        else if (file) view(undefined);
        else pane("");
      }
      if (
        voice ||
        automation ||
        editor ||
        limits ||
        skills ||
        settings ||
        approval ||
        deleting
      )
        return;
      if (e.ctrlKey && e.key === "n") {
        e.preventDefault();
        if (s) void load("new_session", s.id);
        else void load("open");
      }
      if (e.ctrlKey && e.key === "b") {
        e.preventDefault();
        side(!sidebar);
      }
      if (e.ctrlKey && e.key === "j" && s) {
        e.preventDefault();
        pane(panel === "Terminal" ? "" : "Terminal");
      }

      if (e.ctrlKey && e.key === "k") {
        e.preventDefault();
        side(true);
        setTimeout(() => lookup.current?.focus(), 20);
      }
      if (e.ctrlKey && e.key === "o") {
        e.preventDefault();
        void load("open");
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  const answer = async (allow: boolean) => {
    if (!approval) return;
    try {
      await invoke("decide", { id: approval.id, allow });
      review(undefined);
    } catch (e) {
      fail(e);
    }
  };
  const run = async (task = draft, edit?: typeof editor) => {
    if (!s || busy || !task.trim()) return;
    if (!isTauri() && !/^\/(read|search) /.test(task)) {
      warn(
        "Browser preview · Use /read or /search here. Open Relay Desktop to use models and edit files.",
      );
      return;
    }
    if (task.trim().startsWith("/") && uploads.length) {
      warn(
        "Use attachments with a model task. Remove them to run a local command.",
      );
      return;
    }
    if (task.trim().startsWith("/run ") && plan) {
      warn("Turn off Plan mode to run a command.");
      return;
    }
    if (task.trim().startsWith("/run ") && !cfg.commands) {
      type(task);
      setup(true);
      return;
    }
    warn("");
    progress("Starting");
    if (!edit) type("");
    const ch = isTauri()
      ? new Channel<Approval & { type: string; text: string; event: Entry }>()
      : undefined;
    if (ch)
      ch.onmessage = (m) => {
        if (m.type === "delta") delta((t) => t + m.text);
        if (m.type === "phase") progress(m.text);
        if (m.type === "clear") delta("");
        if (m.type === "approval") review(m);
        if (m.type === "event")
          session((old) => old && { ...old, events: [...old.events, m.event] });
      };
    session({ ...s, events: [...s.events, { kind: "user", text: task }] });
    try {
      const result = await invoke<Session>("run", {
        id: s.id,
        request: {
          ...cfg,
          edit,
          task,
          plan,
          limits: { steps, tokens: metered && cap ? cap : null },
          preview: true,
          attachments: uploads,
          verify: plan || !cfg.commands ? "" : verify,
        },
        channel: ch,
      });
      session(result);
      if (edit && result.status !== "Finished") setEditor(edit);
      attach([]);
    } catch (e) {
      fail(e);
      session(s);
      if (edit) setEditor(edit);
      else type(task);
    } finally {
      setPaused(false);
      progress("");
      delta("");
      review(undefined);
      void refresh();
      void scan(s.id);
      view(undefined);
    }
  };
  const openFile = async (path: string) => {
    const id = s?.id;
    try {
      const text = await invoke<string | null>("preview", { id, path });
      if (id === current.current)
        view({ path, text: text ?? "File no longer exists." });
    } catch (e) {
      fail(e);
    }
  };
  const erase = async () => {
    try {
      await invoke("remove", { id: s?.id });
      current.current = "";
      session(undefined);
      project(undefined);
      pane("");
      type("");
      configure(initial);
      void refresh();
    } catch (e) {
      fail(e);
    } finally {
      confirm(false);
    }
  };
  const suggest = (t: string) => {
    type(t);
    requestAnimationFrame(() => input.current?.focus());
  };
  const mention = draft.match(/(?:^|\s)@([^@\n]*)$/)?.[1];
  const files =
    mention === undefined
      ? []
      : (p?.files
          .filter((f) => f.toLowerCase().includes(mention.toLowerCase()))
          .slice(0, 6) ?? []);
  const changes = s?.events.filter((e) => e.kind === "write") ?? [];
  const groups = Array.from(new Set(items.map((i) => i.root)));
  const windowAction = (op: "close" | "toggleMaximize" | "minimize") => {
    if (isTauri()) void getCurrentWindow()[op]();
  };
  return (
    <div
      onClick={(e) => {
        if (!(e.target as HTMLElement).closest(".popup,.model,.localmenu"))
          setMenu("");
      }}
      className={"app" + (light ? " light" : "")}
    >
      <input
        type="file"
        hidden
        ref={folder}
        {...{ webkitdirectory: "" }}
        multiple
        onChange={(e) => {
          const files = Array.from(e.target.files ?? []);
          if (files.length) {
            const item = openFolder(files, initial);
            void load("session", item.id);
          }
          e.target.value = "";
        }}
      />
      <input
        type="file"
        hidden
        multiple
        ref={picker}
        onChange={(e) => {
          void add(Array.from(e.target.files ?? []));
          e.target.value = "";
        }}
      />
      {sidebar && (
        <aside>
          <div data-tauri-drag-region className="brand">
            <img src={logo} />
            Orbyte Relay
            <div data-tauri-drag-region className="spacer" />
            <button aria-label="Hide sidebar" onClick={() => side(false)}>
              <PanelLeft />
            </button>
          </div>
          <button
            disabled={busy}
            onClick={() => (s ? load("new_session", s.id) : load("open"))}
          >
            <SquarePen />
            New thread
          </button>
          <div className="search">
            <Search />
            <input
              ref={lookup}
              placeholder="Search"
              value={search}
              onChange={(e) => filter(e.target.value)}
            />
            <kbd>Ctrl K</kbd>
          </div>
          <button
            disabled={busy}
            className={skills ? "selected" : ""}
            onClick={() => {
              automate(false);
              setMenu("");
              previewSkill(undefined);
              setSkills(true);
            }}
          >
            <BookOpen />
            Skills
          </button>
          <button disabled={busy} onClick={() => setup(true)}>
            <Layers />
            Models
          </button>
          <button
            disabled={busy}
            className={automation ? "selected" : ""}
            onClick={() => {
              setSkills(false);
              setMenu("");
              chooseTab("Schedules");
              automate(true);
            }}
          >
            <Timer />
            Automations
          </button>
          <button disabled={busy} onClick={() => palette(true)}>
            <Command />
            Quick actions<kbd>Ctrl ⇧ P</kbd>
          </button>
          {items.some((i) => pins.includes(i.id)) && (
            <>
              <h4>Pinned</h4>
              {items
                .filter((i) => pins.includes(i.id))
                .map((i) => (
                  <button
                    key={i.id}
                    disabled={busy}
                    onClick={() => load("session", i.id)}
                  >
                    <Pin />
                    <span>{i.title}</span>
                  </button>
                ))}
            </>
          )}
          <h4>
            Threads
            <button
              title="Open project"
              disabled={busy}
              onClick={() => load("open")}
            >
              <FolderPlus />
            </button>
          </h4>
          <nav>
            {!groups.length && (
              <button onClick={() => load("open")}>
                <FolderPlus />
                Add a project
              </button>
            )}
            {groups.map((root) => {
              const matches = items.filter(
                (i) =>
                  i.root === root &&
                  (i.title + " " + root)
                    .toLowerCase()
                    .includes(search.toLowerCase()),
              );
              return (
                matches.length > 0 && (
                  <div key={root}>
                    <div className="folder" title={root}>
                      <FolderOpen />
                      {basename(root)}
                    </div>
                    {matches.map((i) => (
                      <button
                        key={i.id}
                        title={i.title + " · " + i.status}
                        disabled={busy}
                        className={i.id === s?.id ? "selected" : ""}
                        onClick={() => load("session", i.id)}
                      >
                        <span>{i.title}</span>
                      </button>
                    ))}
                  </div>
                )
              );
            })}
          </nav>
          <button
            onClick={() => {
              theme(!light);
              localStorage.theme = light ? "dark" : "light";
            }}
          >
            {light ? <Moon /> : <Sun />}
            {light ? "Dark" : "Light"} theme
          </button>
          <button disabled={busy} onClick={() => setup(true)}>
            <Gear />
            Settings
          </button>
        </aside>
      )}
      <main>
        {(automation || skills) && isTauri() && (
          <div className="libraryControls">
            <div className="winctl">
              <button title="Minimize" onClick={() => windowAction("minimize")}>
                <Minus />
              </button>
              <button
                title="Maximize or restore"
                onClick={() => windowAction("toggleMaximize")}
              >
                <Square />
              </button>
              <button title="Close" onClick={() => windowAction("close")}>
                <X />
              </button>
            </div>
          </div>
        )}
        {skills ? (
          <Skills
            key={initialSkill?.name ?? "library"}
            initialSkill={initialSkill}
            templates={templates}
            close={() => setSkills(false)}
            insert={(skill) => {
              setSkills(false);
              setPlan(skill.mode === "plan");
              suggest(skill.prompt);
            }}
          />
        ) : automation ? (
          <Automation
            key={initialTab}
            initialTab={initialTab}
            id={s?.id}
            root={s?.root}
            config={cfg}
            refresh={() => void refresh()}
            close={() => automate(false)}
            insert={(t) => {
              automate(false);
              setPlan(false);
              suggest(t);
            }}
          />
        ) : (
          <>
            <header data-tauri-drag-region>
              {!sidebar && (
                <button aria-label="Toggle sidebar" onClick={() => side(true)}>
                  <PanelLeft />
                </button>
              )}
              <strong>{s?.events.length ? s.title : "New thread"}</strong>
              {!isTauri() && (
                <span
                  className="previewnote"
                  title="Local files stay in this browser tab. Use Relay Desktop for AI, sandbox and writes."
                >
                  Read-only preview
                </span>
              )}
              {s && <span className="crumb">{p?.name}</span>}
              <div data-tauri-drag-region className="spacer" />
              {p?.branch && (
                <small>
                  <GitBranch />
                  {p.branch}
                </small>
              )}
              {s && (
                <>
                  <button
                    title={pins.includes(s.id) ? "Unpin" : "Pin thread"}
                    className={pins.includes(s.id) ? "selected" : ""}
                    onClick={() => {
                      const next = pins.includes(s.id)
                        ? pins.filter((x) => x !== s.id)
                        : [...pins, s.id];
                      pin(next);
                      localStorage.pinned = JSON.stringify(next);
                    }}
                  >
                    <Pin />
                  </button>
                  <button
                    title="Fork thread"
                    disabled={busy}
                    onClick={() => load("fork", s.id)}
                  >
                    <GitFork />
                  </button>
                  <button
                    title="Terminal"
                    onClick={() => pane(panel === "Terminal" ? "" : "Terminal")}
                  >
                    <Terminal />
                  </button>
                  <button
                    title="Delete session"
                    disabled={busy}
                    onClick={() => confirm(true)}
                  >
                    <Trash2 />
                  </button>
                  <button
                    className={panel ? "selected" : ""}
                    onClick={() => pane(panel ? "" : "Files")}
                  >
                    <PanelRight />
                    Code
                  </button>
                </>
              )}
              {isTauri() && (
                <div className="winctl">
                  <button
                    title="Minimize"
                    onClick={() => windowAction("minimize")}
                  >
                    <Minus />
                  </button>
                  <button
                    title="Maximize or restore"
                    onClick={() => windowAction("toggleMaximize")}
                  >
                    <Square />
                  </button>
                  <button title="Close" onClick={() => windowAction("close")}>
                    <X />
                  </button>
                </div>
              )}
            </header>
            <div className="body">
              <div className={s?.events.length ? "center" : "center empty"}>
                <div className={"flow" + (!s?.events.length ? " start" : "")}>
                  {!s?.events.length ? (
                    <div className="welcome">
                      <h1>{plan ? "What should we plan?" : "Let’s build"}</h1>
                      <button className="project" onClick={() => load("open")}>
                        <span>{p?.name ?? "Select a project"}</span>
                        <ChevronDown />
                      </button>
                    </div>
                  ) : (
                    <div className="thread">
                      {s.events.map((e, i) =>
                        e.kind === "plan" ? (
                          <Plan
                            key={i}
                            value={e.text}
                            implement={(text) => {
                              setPlan(false);
                              suggest(
                                "Implement this plan, checking each step:\n" +
                                  text,
                              );
                            }}
                          />
                        ) : (
                          <div key={i} className="checkpoint">
                            <RecordView e={e} />
                            {!busy &&
                              [
                                "agent",
                                "read",
                                "search",
                                "command",
                                "remote",
                                "error",
                              ].includes(e.kind) && (
                                <button
                                  className="forkpoint"
                                  title="Copy conversation through this point. Files remain shared."
                                  onClick={() => load("fork", s.id, i)}
                                >
                                  <GitFork />
                                  Fork here
                                </button>
                              )}
                          </div>
                        ),
                      )}
                      {stream && (
                        <article>
                          <b>Relay</b>
                          <div>{stream}</div>
                        </article>
                      )}
                      {busy && <small className="phase">{phase}</small>}
                      {!busy && changes.length > 0 && (
                        <button
                          className="reviewbutton"
                          onClick={() => pane("Changes")}
                        >
                          <FileCode2 />
                          {changes.length}{" "}
                          {changes.length === 1 ? "edit" : "edits"}
                          <div className="spacer" />
                          Review changes
                          <ChevronRight />
                        </button>
                      )}
                      <div ref={end} />
                    </div>
                  )}
                </div>
                <div className="dock">
                  {error && (
                    <button className="warning" onClick={() => warn("")}>
                      {error} ×
                    </button>
                  )}
                  {remote(cfg.provider) && (
                    <p className="warning">
                      Sending tasks, attachments, recent history, file names and
                      AGENTS.md to {cfg.provider}.
                    </p>
                  )}
                  <div
                    className={
                      "composer" +
                      (plan ? " planning" : "") +
                      (drag ? " drag" : "")
                    }
                    onDragOver={(e) => {
                      e.preventDefault();
                      dragging(true);
                    }}
                    onDragLeave={() => dragging(false)}
                    onDrop={(e) => {
                      e.preventDefault();
                      dragging(false);
                      if (!busy) void add(Array.from(e.dataTransfer.files));
                    }}
                  >
                    {plan && (
                      <div className="planhint">
                        <ListChecks />
                        Plan · Read and search only
                        <span>Review the plan before coding</span>
                      </div>
                    )}
                    <Attachments
                      files={uploads}
                      remove={(i) => attach(uploads.filter((_, n) => n !== i))}
                    />

                    {menu === "model" && (
                      <div className="popup pickerMenu">
                        <h4>Choose model</h4>
                        {Object.entries(models)

                          .map(([id, model]) => (
                            <button
                              key={id}
                              className={id === cfg.provider ? "selected" : ""}
                              onClick={() => {
                                if (remote(id) && id !== cfg.provider) {
                                  pickProvider(id);
                                  setup(true);
                                  setMenu("");
                                  return;
                                }
                                configure({
                                  ...cfg,
                                  provider: id,
                                  model:
                                    id === cfg.provider ? cfg.model : model,
                                });
                                setMenu("");
                              }}
                            >
                              {id}
                              <small>
                                {remote(id) && id !== cfg.provider ? (
                                  <>Connect</>
                                ) : id === cfg.provider ? (
                                  cfg.model
                                ) : (
                                  model
                                )}
                              </small>
                            </button>
                          ))}
                        <hr />
                        <button
                          onClick={() => {
                            setup(true);
                            setMenu("");
                          }}
                        >
                          <Gear />
                          Configure providers
                        </button>
                      </div>
                    )}
                    {menu === "local" && (
                      <div className="popup left">
                        <button onClick={() => load("open")}>
                          <FolderOpen />
                          Open folder
                        </button>
                        {s && (
                          <>
                            <button
                              onClick={() => {
                                setMenu("");
                                suggest("/run git status --short");
                              }}
                            >
                              <GitBranch />
                              Git status
                            </button>
                            <button
                              onClick={() => {
                                setMenu("");
                                suggest(
                                  "/run git diff --no-ext-diff --no-textconv",
                                );
                              }}
                            >
                              <FileCode2 />
                              Review diff
                            </button>
                          </>
                        )}
                      </div>
                    )}

                    {files.length > 0 && (
                      <div className="mentions">
                        {files.map((f) => (
                          <button
                            key={f}
                            onClick={() =>
                              suggest(
                                draft.slice(0, draft.lastIndexOf("@")) +
                                  "@" +
                                  f +
                                  " ",
                              )
                            }
                          >
                            <FileCode2 />
                            {f}
                          </button>
                        ))}
                      </div>
                    )}

                    <textarea
                      ref={input}
                      onPaste={(e) => {
                        if (e.clipboardData.files.length) {
                          e.preventDefault();
                          void add(Array.from(e.clipboardData.files));
                        }
                      }}
                      rows={2}
                      disabled={busy}
                      value={draft}
                      placeholder={
                        busy
                          ? "Working…"
                          : plan
                            ? "Describe what you want to plan"
                            : "Ask anything, @ to mention files, / for commands"
                      }
                      onChange={(e) => type(e.target.value)}
                      onKeyDown={(e) => {
                        if (
                          e.key === "Enter" &&
                          !e.shiftKey &&
                          !e.nativeEvent.isComposing
                        ) {
                          e.preventDefault();
                          if (!s) void load("open");
                          else void run();
                        }
                      }}
                    />
                    <div className="row">
                      <button
                        title="Attach files"
                        aria-label="Attach files"
                        disabled={busy}
                        onClick={() => picker.current?.click()}
                      >
                        <Paperclip />
                      </button>
                      <button
                        aria-label="Voice input"
                        title="Voice input"
                        disabled={busy}
                        onClick={() => speak(true)}
                      >
                        <Mic />
                      </button>
                      <div className="modeSwitch" aria-label="Agent mode">
                        <button
                          aria-pressed={!plan}
                          disabled={busy}
                          onClick={() => setPlan(false)}
                        >
                          <Bot />
                          Agent
                        </button>
                        <button
                          aria-pressed={plan}
                          disabled={busy}
                          onClick={() => setPlan(true)}
                        >
                          <ListChecks />
                          Plan
                        </button>
                      </div>
                      <div data-tauri-drag-region className="spacer" />
                      <button
                        className="model"
                        disabled={busy}
                        onClick={() => setMenu(menu === "model" ? "" : "model")}
                      >
                        <span>
                          {cfg.model === "default"
                            ? cfg.provider
                            : cfg.provider + " · " + cfg.model}
                        </span>
                        <ChevronDown />
                      </button>
                      {busy && isTauri() && (
                        <button
                          disabled={!!approval}
                          title="Pause at the next model or action boundary"
                          onClick={async () => {
                            try {
                              await invoke("pause", { paused: !paused });
                              setPaused(!paused);
                            } catch (e) {
                              fail(e);
                            }
                          }}
                        >
                          {paused ? "Resume" : "Pause"}
                        </button>
                      )}
                      {busy ? (
                        <button
                          className="send"
                          aria-label="Cancel task"
                          onClick={() => invoke("cancel")}
                        >
                          <Square />
                        </button>
                      ) : (
                        <button
                          className="send"
                          aria-label="Send task"
                          disabled={!draft.trim()}
                          onClick={() => (s ? run() : load("open"))}
                        >
                          <ArrowUp />
                        </button>
                      )}
                    </div>
                  </div>
                  {cfg.commands && !plan && (
                    <label className="verify">
                      <ClipboardCheck />
                      Before applying
                      <input
                        placeholder="Optional required check, e.g. node test.js"
                        value={verify}
                        disabled={busy}
                        onChange={(e) => verifyWith(e.target.value)}
                      />
                    </label>
                  )}
                  <div className="meta">
                    <button
                      className="localmenu"
                      disabled={busy}
                      onClick={() => setMenu(menu === "local" ? "" : "local")}
                    >
                      <Monitor />
                      Local
                      <ChevronDown />
                    </button>
                    <button disabled={busy} onClick={() => setup(true)}>
                      {cfg.local ? <ShieldCheck /> : <Globe />}
                      {cfg.local ? "Local only" : cfg.provider} ·{" "}
                      {plan
                        ? "Read only"
                        : cfg.commands
                          ? "Sandbox"
                          : "Review edits"}
                      <ChevronDown />
                    </button>
                    <div data-tauri-drag-region className="spacer" />
                    <button
                      disabled={busy}
                      onClick={() => showLimits(true)}
                      aria-label="Task limits"
                    >
                      {steps} calls
                      {metered && cap > 0 ? " · " + cap + " tokens" : ""}
                      <ChevronDown />
                    </button>
                    <small>{s?.events.length ? s.status : null}</small>
                  </div>
                  {!s?.events.length && (
                    <div className="examples">
                      {templates.slice(0, 3).map(([label, t], i) => (
                        <button key={label} onClick={() => suggest(t)}>
                          {[<Layers />, <GitBranch />, <Terminal />][i]}
                          {label}
                        </button>
                      ))}
                    </div>
                  )}
                  {draft === "/" && (
                    <div className="slashmenu">
                      {[
                        "/read ",
                        "/search ",
                        "/compact ",
                        "/rewind",
                        "/run ",
                        "/run git status --short",
                        "/run git diff --no-ext-diff --no-textconv",
                      ].map((c) => (
                        <button key={c} onClick={() => suggest(c)}>
                          {c}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              </div>
              {editor && !busy && (
                <Dialog
                  title={"Edit " + editor.path}
                  close={() => setEditor(undefined)}
                >
                  <textarea
                    className="codeedit"
                    aria-label="File contents"
                    spellCheck={false}
                    value={editor.after}
                    onChange={(e) =>
                      setEditor({
                        ...editor,
                        after: editor.before.includes("\r\n")
                          ? e.target.value.replace(/\r?\n/g, "\r\n")
                          : e.target.value,
                      })
                    }
                  />
                  <p>
                    {cfg.commands && verify.trim()
                      ? "Check before saving: " + verify
                      : "Review the diff before saving. No verification command selected."}
                  </p>
                  <footer>
                    <button onClick={() => setEditor(undefined)}>Cancel</button>
                    <button
                      className="primary"
                      disabled={
                        editor.before === editor.after ||
                        !!uploads.length ||
                        plan
                      }
                      onClick={() => {
                        setEditor(undefined);
                        void run("/edit", editor);
                      }}
                    >
                      Review edit
                    </button>
                  </footer>
                </Dialog>
              )}
              {limits && (
                <Dialog title="Task limits" close={() => showLimits(false)}>
                  <form
                    className="budgets"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const f = new FormData(e.currentTarget);
                      setSteps(Number(f.get("steps")));
                      if (metered) setCap(Number(f.get("tokens")));
                      showLimits(false);
                    }}
                  >
                    <label>
                      Maximum model calls
                      <input
                        required
                        name="steps"
                        type="number"
                        min="1"
                        max="64"
                        defaultValue={steps}
                      />
                    </label>
                    <label>
                      Reported tokens per task
                      <input
                        disabled={!metered}
                        name="tokens"
                        type="number"
                        min="1"
                        max="10000000"
                        placeholder="No limit"
                        defaultValue={metered && cap ? cap : ""}
                      />
                    </label>
                    <p>
                      {metered
                        ? "Relay checks usage after each response. A call can exceed the limit and incur charges."
                        : "Token limits require the OpenAI or Anthropic API. Other adapters use the model call limit."}
                    </p>
                    <p>
                      When a limit stops the task, unapplied changes are
                      discarded. These settings last until you close Relay.
                    </p>
                    <footer>
                      <button type="button" onClick={() => showLimits(false)}>
                        Cancel
                      </button>
                      <button className="primary">Apply limits</button>
                    </footer>
                  </form>
                </Dialog>
              )}
              {panel && s && (
                <div
                  className={
                    "inspector" + (panel === "Changes" ? " reviewpane" : "")
                  }
                >
                  <header>
                    {["Files", "Changes", "Terminal"].map((t) => (
                      <button
                        key={t}
                        className={panel === t ? "selected" : ""}
                        onClick={() => pane(t)}
                      >
                        {t}
                        {t === "Changes" ? " " + changes.length : ""}
                      </button>
                    ))}
                    <button
                      title="Refresh"
                      onClick={() => {
                        view(undefined);
                        void scan(s.id);
                      }}
                    >
                      <RotateCw />
                    </button>
                  </header>
                  {panel === "Files" ? (
                    file ? (
                      <>
                        <button onClick={() => view(undefined)}>
                          <ArrowLeft />
                          {file.path}
                        </button>
                        <pre>{file.text}</pre>
                        {isTauri() && (
                          <button
                            disabled={busy || plan || !!uploads.length}
                            onClick={() =>
                              setEditor({
                                path: file.path,
                                before: file.text,
                                after: file.text,
                              })
                            }
                          >
                            Edit file
                          </button>
                        )}
                        <button
                          disabled={busy}
                          onClick={() => run("/read " + file.path)}
                        >
                          Add to session
                        </button>
                      </>
                    ) : (
                      <>
                        <input
                          placeholder="Find file…"
                          value={query}
                          onChange={(e) => find(e.target.value)}
                        />
                        <p>
                          {p?.files.length ?? 0}
                          {p?.truncated ? "+" : ""} indexed files
                        </p>
                        {p?.files
                          .filter((f) =>
                            f.toLowerCase().includes(query.toLowerCase()),
                          )
                          .map((f) => (
                            <button
                              className="file"
                              key={f}
                              title={f}
                              onClick={() => openFile(f)}
                            >
                              <FileCode2 />
                              <span>{f}</span>
                            </button>
                          ))}
                      </>
                    )
                  ) : panel === "Changes" ? (
                    <>
                      <p>Edits approved in this session</p>
                      {changes.length > 0 && (
                        <button
                          disabled={busy || plan}
                          onClick={() => run("/rewind")}
                        >
                          Review rewind of last edited turn
                        </button>
                      )}
                      {changes.map((e, i) => (
                        <div key={i}>
                          <RecordView e={e} expanded />
                          {e.detail &&
                            JSON.parse(e.detail).existing &&
                            !e.detail.includes("[redacted]") && (
                              <button
                                disabled={busy || plan}
                                onClick={() =>
                                  run("/restore " + s.events.indexOf(e))
                                }
                              >
                                Review undo
                              </button>
                            )}
                        </div>
                      ))}
                      <button
                        disabled={busy}
                        onClick={() =>
                          run("/run git diff --no-ext-diff --no-textconv")
                        }
                      >
                        View Git diff
                      </button>
                    </>
                  ) : (
                    <>
                      <p>
                        Local commands use an offline snapshot. Remote tools
                        require separate approval.
                      </p>
                      <button disabled={busy} onClick={() => suggest("/run ")}>
                        <Terminal />
                        Enter command
                      </button>
                      {s.events
                        .filter(
                          (e) =>
                            e.kind.includes("command") ||
                            e.kind === "remote" ||
                            e.kind === "computer",
                        )
                        .map((e, i) => (
                          <RecordView e={e} key={i} />
                        ))}
                    </>
                  )}
                </div>
              )}
            </div>
          </>
        )}{" "}
      </main>
      {quick && (
        <Palette
          close={() => palette(false)}
          templates={templates}
          useSkill={(skill) => {
            automate(false);
            previewSkill(skill);
            setSkills(true);
          }}
          options={[
            {
              label: "Voice input",
              hint: "Offline · TinyASR",
              run: () => speak(true),
            },
            {
              label: "Connect a model",
              hint: "API key, CLI or local",
              run: () => setup(true),
            },
            ...(
              ["Schedules", "Browser", "Computer", "MCP", "Worktrees"] as Tab[]
            ).map((tab, i) => ({
              label: tab,
              hint: [
                "Desktop · project",
                "Playwright or Chromium",
                "Linux or Windows",
                "Local or HTTPS",
                "Git project",
              ][i],
              run: () => {
                chooseTab(tab);
                setSkills(false);
                automate(true);
              },
            })),
            {
              label: "Review test results",
              hint: s ? "Terminal history" : "Open a project",
              run: () => {
                if (!s) {
                  void load("open");
                  return;
                }
                setSkills(false);
                automate(false);
                pane("Terminal");
              },
            },
            {
              label: "Plan mode",
              hint: "Read only",
              run: () => {
                setSkills(false);
                automate(false);
                setPlan(true);
              },
            },
          ]}
        />
      )}
      {voice && (
        <Voice
          command={(intent) => {
            speak(false);
            if (intent === "open skills") {
              automate(false);
              previewSkill(undefined);
              setSkills(true);
            } else if (intent === "open automations") {
              setSkills(false);
              chooseTab("Schedules");
              automate(true);
            } else if (intent === "open models") setup(true);
            else if (intent.endsWith("mode")) setPlan(intent === "plan mode");
            else if (intent.endsWith("theme")) {
              theme(intent === "light theme");
              localStorage.theme = intent.split(" ")[0];
            }
          }}
          close={() => speak(false)}
          insert={(text) => {
            setSkills(false);
            automate(false);
            speak(false);
            suggest(draft ? draft + " " + text : text);
          }}
        />
      )}
      {settings && (
        <Settings
          config={
            requested
              ? {
                  ...cfg,
                  provider: requested,
                  model: models[requested],
                  local: false,
                }
              : cfg
          }
          close={() => {
            pickProvider(undefined);
            setup(false);
          }}
          save={(v) => {
            pickProvider(undefined);
            configure(v);
            setup(false);
          }}
        />
      )}
      {approval && (
        <Review request={approval} answer={answer} provider={cfg.provider} />
      )}
      {deleting && (
        <Dialog title="Delete session?" close={() => confirm(false)}>
          <p>
            This removes the conversation and recorded diffs. Project files stay
            unchanged.
          </p>
          <footer>
            <button onClick={() => confirm(false)}>Cancel</button>
            <button onClick={erase}>Delete session</button>
          </footer>
        </Dialog>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
