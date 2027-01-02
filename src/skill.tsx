import { useState, useRef } from "react";
import {
  ArrowLeft,
  Plus,
  Upload,
  Search,
  Compass,
  GitPullRequest,
  FlaskConical,
  BookOpen,
  Accessibility,
  Database,
  FileCode2,
  ShieldCheck,
  ChevronRight,
  Bookmark,
  Download,
} from "lucide-react";
import { Dialog } from "./components";

export type Skill = { name: string; mode: "plan" | "agent"; prompt: string };
const icons = [
  Compass,
  GitPullRequest,
  FlaskConical,
  BookOpen,
  Accessibility,
  Database,
  FileCode2,
  ShieldCheck,
];
const storage = "relay.userSkills.v1";
function valid(value: Skill) {
  return (
    value &&
    typeof value.name === "string" &&
    !!value.name.trim() &&
    value.name.length <= 60 &&
    typeof value.prompt === "string" &&
    !!value.prompt.trim() &&
    !value.prompt.trim().startsWith("/") &&
    ["plan", "agent"].includes(value.mode) &&
    !/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u202a-\u202e\u2066-\u2069]/.test(
      value.name + value.prompt,
    ) &&
    new Blob([JSON.stringify({ ...value, version: 1 })]).size <= 16384
  );
}
function read() {
  try {
    const values = JSON.parse(localStorage.getItem(storage) ?? "[]");
    return Array.isArray(values) ? (values.filter(valid) as Skill[]) : [];
  } catch {
    return [];
  }
}
function decode(name: string, source: string): Skill {
  if (name.toLowerCase().endsWith(".txt"))
    return { name: name.slice(0, -4), mode: "plan", prompt: source };
  if (name.toLowerCase().endsWith(".md")) {
    const doc = source.replace(/\r\n/g, "\n");
    const match = doc.match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/);
    if (!match) throw Error();
    const title = match[1]
      .match(/^name:\s*(.+)$/m)?.[1]
      ?.trim()
      .replace(/^["']|["']$/g, "");
    if (!title) throw Error();
    return { name: title, mode: "plan", prompt: match[2].trim() };
  }
  const data = JSON.parse(source);
  if (
    Object.keys(data).sort().join() !== "mode,name,prompt,version" ||
    data.version !== 1
  )
    throw Error();
  return { name: data.name, mode: data.mode, prompt: data.prompt };
}
const curated: (Skill & { source: string })[] = [
  {
    name: "Fix GitHub Actions",
    mode: "agent",
    prompt:
      "Use the supplied check logs, workflow YAML and lockfiles. Find the earliest actionable failure and distinguish runner, permission and code issues. Reproduce the failing command when available, suggest a small fix and document the rerun. Never weaken a required check. If logs are missing, ask for the failing step.",
    source:
      "https://github.com/openai/skills/tree/main/skills/.curated/gh-fix-ci",
  },
  {
    name: "Test a web app",
    mode: "agent",
    prompt:
      "Choose one important user journey and a failure case. Inspect the app to identify stable controls, initial state and visible outcomes. Use browser actions on a supported page or write a focused Playwright test. Record what you could run, what broke, and how to reproduce it.",
    source:
      "https://github.com/anthropics/skills/tree/main/skills/webapp-testing",
  },
  {
    name: "Optimize React",
    mode: "agent",
    prompt:
      "Trace a slow interaction through the React tree. Prioritize unnecessary sequential requests, expensive client imports and duplicate renders. Pick one measurable change. Compare before and after with the same input, and explain any behavior changes.",
    source:
      "https://github.com/vercel-labs/agent-skills/tree/main/skills/react-best-practices",
  },
  {
    name: "Diagnose a bug",
    mode: "plan",
    prompt:
      "Get a minimal example and the expected result. Trace data from the earliest wrong value to the failure. Compare a working case, name one likely cause and propose a test that could disprove it. Report evidence and remaining unknowns before editing.",
    source:
      "https://github.com/obra/superpowers/tree/main/skills/systematic-debugging",
  },
  {
    name: "Develop test first",
    mode: "agent",
    prompt:
      "Choose a single observable behavior. Write one focused regression test and show that it fails for the expected reason. Implement the smallest correction, run the test and then adjacent cases. Refactor only while the tests stay green.",
    source:
      "https://github.com/obra/superpowers/tree/main/skills/test-driven-development",
  },
  {
    name: "Design a frontend",
    mode: "agent",
    prompt:
      "Identify the primary task and match the project's existing visual language. Build a clear hierarchy with considered typography, spacing, contrast and focus states. Handle empty, loading and failed states. Check narrow layouts and both themes, then describe what was verified.",
    source:
      "https://github.com/anthropics/skills/tree/main/skills/frontend-design",
  },
];
function standard(templates: string[][]) {
  return [
    ...templates,
    [
      "Audit accessibility",
      "Review the main interface for keyboard navigation, focus order, semantic controls and color contrast. Give prioritized findings with file references.",
    ],
    [
      "Review a migration",
      "Inspect the schema and migration files. Identify risks to existing data, rollback steps and tests for a safe deployment.",
    ],
    [
      "Refactor a module",
      "Find one repeated pattern in the selected module. Propose a small refactor, preserve behavior and verify it with focused tests.",
    ],
    [
      "Check permissions",
      "Trace the trust boundaries around sensitive actions. Explain where authorization is checked and propose defensive regression tests.",
    ],
  ].map(([name, prompt], i): Skill => ({
    name,
    prompt,
    mode: [2, 3, 6].includes(i) ? "agent" : "plan",
  }));
}
export function skillCatalog(templates: string[][]) {
  return [...read(), ...curated, ...standard(templates)];
}
export function Skills({
  templates,
  initialSkill,
  insert,
  close,
}: {
  templates: string[][];
  initialSkill?: Skill;
  insert: (s: Skill) => void;
  close: () => void;
}) {
  const defaults = standard(templates);
  const [mine, save] = useState(read),
    [query, search] = useState(""),
    [error, fail] = useState(""),
    [item, edit] = useState<Skill | undefined>(initialSkill),
    [index, select] = useState(-1),
    [remove, confirm] = useState(false);
  const [source, reference] = useState(
    curated.find((c) => c === initialSkill)?.source ?? "",
  );
  const picker = useRef<HTMLInputElement>(null);
  const open = (s: Skill, i = -1) => {
    fail("");
    confirm(false);
    reference(curated.find((c) => c === s)?.source ?? "");
    select(i);
    edit(s);
  };
  const persist = (next: Skill[]) => {
    try {
      localStorage.setItem(storage, JSON.stringify(next));
      save(next);
      edit(undefined);
      search("");
    } catch {
      fail("Device storage unavailable. Export a copy instead.");
    }
  };
  const group = (title: string, items: Skill[], custom = false) => {
    const hits = items
      .map((s, i) => ({ s, i }))
      .filter(({ s }) =>
        (s.name + " " + s.prompt + " " + s.mode)
          .toLowerCase()
          .includes(query.trim().toLowerCase()),
      );
    if (!hits.length) return null;
    return (
      <div className="libraryGroup">
        <h2>
          {title} <small>{hits.length}</small>
        </h2>
        <div className="libraryGrid">
          {hits.map(({ s, i }) => {
            const Icon = custom ? Bookmark : icons[i];
            return (
              <button
                className="libraryItem"
                key={i}
                onClick={() => open(s, custom ? i : -1)}
              >
                <i className={"glyph tone" + (custom ? 3 : i % 5)}>
                  <Icon />
                </i>
                <div>
                  <strong>{s.name}</strong>
                  <p>{s.prompt}</p>
                  <small>{s.mode === "plan" ? "Plan" : "Code"}</small>
                </div>
                <ChevronRight />
              </button>
            );
          })}
        </div>
      </div>
    );
  };
  const community = group("Inspired by GitHub", curated);
  const saved = group("My skills", mine, true),
    built = group("Built in", defaults);
  return (
    <div className="library">
      <header data-tauri-drag-region>
        <button onClick={close} aria-label="Back to thread">
          <ArrowLeft />
        </button>
        Skills
      </header>
      <div className="libraryBody">
        <div className="libraryHead">
          <h1>Skills</h1>
          <div className="spacer" />
          <button
            className="outline"
            onClick={() => open({ name: "", mode: "plan", prompt: "" })}
          >
            Paste text
          </button>
          <div className="import-skill">
            <input
              ref={picker}
              hidden
              type="file"
              accept=".json,.md,.txt"
              onChange={async (e) => {
                const file = e.target.files?.[0];
                e.target.value = "";
                if (!file) return;
                try {
                  if (file.size > 16384) throw Error();
                  const skill = decode(file.name, await file.text());
                  if (!valid(skill)) throw Error();
                  open(skill);
                } catch {
                  fail(
                    "Invalid skill. Use a version 1 JSON prompt or SKILL.md under 16 KB without a leading slash command.",
                  );
                }
              }}
            />
            <button className="outline" onClick={() => picker.current?.click()}>
              <Upload />
              Import
            </button>
          </div>
          <button
            className="primary"
            onClick={() => open({ name: "", prompt: "", mode: "plan" })}
          >
            <Plus />
            New skill
          </button>
        </div>
        <p>
          Save instructions you use often. Review and edit them before sending.
        </p>
        <div className="librarySearch">
          <Search />
          <input
            placeholder="Search skills"
            value={query}
            onChange={(e) => search(e.target.value)}
          />
        </div>
        {error && !item && <p role="alert">{error}</p>}
        {saved}
        {community}
        {built}
        {!saved && !built && !community && <p>No skills match your search.</p>}
      </div>
      {item && (
        <Dialog
          title={index >= 0 ? "Edit skill" : "Skill details"}
          close={() => edit(undefined)}
        >
          {source && (
            <p>
              Original Relay prompt inspired by{" "}
              <button
                className="outline"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(source);
                    fail("Source link copied.");
                  } catch {
                    fail(source);
                  }
                }}
              >
                {source.replace("https://github.com/", "")} · Copy link
              </button>
            </p>
          )}
          <label>
            Name
            <input
              maxLength={60}
              value={item.name}
              placeholder="Review my pull request"
              onChange={(e) => edit({ ...item, name: e.target.value })}
            />
          </label>
          <label>
            Mode
            <select
              value={item.mode}
              onChange={(e) =>
                edit({ ...item, mode: e.target.value as Skill["mode"] })
              }
            >
              <option value="plan">Plan · read only</option>
              <option value="agent">Code · review changes</option>
            </select>
          </label>
          <label>
            Instructions
            <textarea
              className="skillText"
              placeholder="Paste instructions or a SKILL.md file here"
              onPaste={(e) => {
                const content = e.clipboardData.getData("text/plain");
                if (!item.prompt && content.trimStart().startsWith("---")) {
                  try {
                    const decoded = decode("SKILL.md", content.trimStart());
                    if (!valid(decoded)) throw Error();
                    e.preventDefault();
                    edit(decoded);
                  } catch {
                    fail("Check the SKILL.md name and body before saving.");
                  }
                }
              }}
              value={item.prompt}
              onChange={(e) => edit({ ...item, prompt: e.target.value })}
            />
          </label>
          <p>
            Review imported instructions carefully. Only prompt text is used.
            Saved skills are stored locally in plain text. Leave out secrets.
          </p>
          {error && <p role="alert">{error}</p>}
          <footer>
            {index >= 0 && (
              <button
                onClick={() =>
                  remove
                    ? persist(mine.filter((_, i) => i !== index))
                    : confirm(true)
                }
              >
                {remove ? "Confirm removal" : "Remove"}
              </button>
            )}
            <button
              aria-label="Export skill"
              disabled={!valid(item)}
              onClick={() => {
                const a = document.createElement("a");
                a.download = "skill.relay.json";
                a.href = URL.createObjectURL(
                  new Blob([JSON.stringify({ ...item, version: 1 }, null, 2)], {
                    type: "application/json",
                  }),
                );
                a.click();
                setTimeout(() => URL.revokeObjectURL(a.href), 1000);
              }}
            >
              <Download />
            </button>
            <div className="spacer" />
            <button
              className="outline"
              disabled={!valid(item)}
              onClick={() =>
                persist(
                  index < 0
                    ? [item, ...mine]
                    : mine.map((s, i) => (i === index ? item : s)),
                )
              }
            >
              {index < 0 ? "Save skill" : "Save changes"}
            </button>
            <button
              className="primary"
              disabled={!valid(item)}
              onClick={() => insert(item)}
            >
              Insert into composer
            </button>
          </footer>
        </Dialog>
      )}
    </div>
  );
}
