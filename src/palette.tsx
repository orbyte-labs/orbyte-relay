import { useRef, useState, useEffect } from "react";
import { Dialog } from "./components";
import { skillCatalog, type Skill } from "./skill";
import { Search, BookOpen, ArrowRight, Workflow } from "lucide-react";
type Option = { label: string; hint: string; run: () => void };
export function Palette({
  options,
  templates,
  useSkill,
  close,
}: {
  options: Option[];
  templates: string[][];
  useSkill: (skill: Skill) => void;
  close: () => void;
}) {
  const [query, filter] = useState(""),
    [selected, pick] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const [skills] = useState(() => skillCatalog(templates));
  const all = [
    ...options,
    ...skills.map((s) => ({
      label: s.name,
      hint: "Skill · " + s.mode,
      run: () => useSkill(s),
    })),
  ].filter((x) =>
    (x.label + " " + x.hint).toLowerCase().includes(query.trim().toLowerCase()),
  );
  useEffect(() => {
    list.current?.children[selected]?.scrollIntoView({ block: "nearest" });
  }, [selected, query]);
  function go(i: number) {
    if (all[i]) {
      close();
      all[i].run();
    }
  }
  return (
    <Dialog title="Quick actions" close={close}>
      <div className="librarySearch">
        <Search />
        <input
          autoFocus
          placeholder="Find a workflow or skill"
          aria-label="Find a workflow or skill"
          value={query}
          onChange={(e) => {
            filter(e.target.value);
            pick(0);
          }}
          onKeyDown={(e) => {
            if (!all.length) return;
            if (e.key === "Enter") {
              e.preventDefault();
              go(selected);
            }
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              pick(
                (selected + (e.key === "ArrowDown" ? 1 : -1) + all.length) %
                  all.length,
              );
            }
          }}
        />
      </div>
      <div ref={list} className="actionsList">
        {all.map(({ label, hint }, i) => (
          <button
            onClick={() => go(i)}
            key={i}
            className={selected === i ? "selected" : ""}
          >
            {hint.startsWith("Skill") ? <BookOpen /> : <Workflow />}
            <span>{label}</span>
            <div className="spacer" />
            <small>{hint}</small>
            <ArrowRight />
          </button>
        ))}
      </div>
      {!all.length && <p>No matching actions.</p>}
      <small>↑ ↓ Navigate · Enter Select · Esc Close</small>
    </Dialog>
  );
}
