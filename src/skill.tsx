import { useState } from "react";
type Skill = { name: string; mode: "plan" | "agent"; prompt: string };
export function ImportSkill({ insert }: { insert: (skill: Skill) => void }) {
  const [skill, setSkill] = useState<Skill>();
  const [error, setError] = useState(false);
  return (
    <section className="import-skill">
      <label>
        Import a prompt skill
        <input
          type="file"
          accept=".json"
          onChange={async (e) => {
            const f = e.target.files?.[0];
            setSkill(undefined);
            setError(false);
            if (!f) return;
            try {
              if (f.size > 16384) throw Error();
              const data = JSON.parse(await f.text());
              if (
                Object.keys(data).sort().join() !==
                  "mode,name,prompt,version" ||
                data.version !== 1 ||
                !["plan", "agent"].includes(data.mode) ||
                typeof data.name !== "string" ||
                !data.name.trim() ||
                data.name.length > 60 ||
                typeof data.prompt !== "string" ||
                !data.prompt.trim() ||
                data.prompt.trim().startsWith("/") ||
                /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u202a-\u202e\u2066-\u2069]/.test(
                  data.prompt + data.name,
                )
              )
                throw Error();
              setSkill(data);
            } catch {
              setError(true);
            }
          }}
        />
      </label>
      {error && (
        <p role="alert">
          Invalid skill. Choose a version 1 JSON prompt up to 16 KB without
          slash commands.
        </p>
      )}
      {skill && (
        <>
          <strong>
            {skill.name} · {skill.mode}
          </strong>
          <pre>{skill.prompt}</pre>
          <button className="skill" onClick={() => insert(skill)}>
            Insert into composer
          </button>
        </>
      )}
    </section>
  );
}
