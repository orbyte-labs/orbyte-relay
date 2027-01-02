import { safePath } from "./context";
import type { Entry, Config } from "./components";

type Thread = Config & {
  id: string;
  root: string;
  title: string;
  status: string;
  events: Entry[];
  files: Map<string, File>;
};
const threads = new Map<string, Thread>();
export function openFolder(files: File[], config: Config) {
  const name = files[0]?.webkitRelativePath.split("/")[0] || "Local folder";
  const map = new Map<string, File>();
  for (const f of files) {
    const path = f.webkitRelativePath.split("/").slice(1).join("/");
    if (path && safePath(path)) map.set(path, f);
    if (map.size >= 5000) break;
  }
  const thread = {
    ...config,
    local: true,
    commands: false,
    id: crypto.randomUUID(),
    title: "New thread",
    root: name,
    files: map,
    events: [],
    status: "Preview",
  };
  threads.set(thread.id, thread);
  return thread;
}
export async function previewInvoke<T>(
  method: string,
  args: Record<string, unknown> = {},
): Promise<T> {
  const s = threads.get(String(args.id));
  if (method === "history") return [...threads.values()].reverse() as T;
  if (!s) throw Error("Open a folder first");
  const text = async (path: string) => {
    const file = s.files.get(path);
    if (!file || file.size > 131072)
      throw Error("Choose an indexed text file up to 128 KiB");
    const data = await file.text();
    if (data.includes("\0")) throw Error("Binary file");
    return data;
  };
  switch (method) {
    case "session":
      return s as T;
    case "new_session":
    case "fork": {
      const next = {
        ...s,
        id: crypto.randomUUID(),
        events:
          method === "fork"
            ? s.events.slice(
                0,
                typeof args.through === "number" ? args.through + 1 : undefined,
              )
            : [],
        title: method === "fork" ? "Fork · " + s.title : "New thread",
      };
      threads.set(next.id, next);
      return next as T;
    }
    case "remove":
      threads.delete(s.id);
      return undefined as T;
    case "inspect":
      return {
        name: s.root,
        root: s.root,
        files: [...s.files.keys()].sort(),
        truncated: s.files.size >= 5000,
      } as T;
    case "preview":
      return (await text(String(args.path))) as T;
    case "run": {
      const task = (args.request as { task: string }).task.trim();
      const path = task.slice(task.indexOf(" ") + 1);
      let result: Entry;
      if (task.startsWith("/read "))
        result = { kind: "read", text: path, detail: await text(path) };
      else if (task.startsWith("/search ")) {
        const hits: string[] = [];
        let n = 0;
        for (const [f, file] of s.files) {
          n += file.size;
          if (n > 24000000 || hits.length >= 50) break;
          try {
            const body = await text(f);
            const match = body.split("\n").find((l) => l.includes(path));
            if (match) hits.push(f + " · " + match.slice(0, 180));
          } catch {
            continue;
          }
        }
        result = {
          kind: "search",
          text: path,
          detail: hits.join("\n") || "No matches",
        };
      } else
        throw Error(
          "This browser preview supports /read and /search. Use the installed desktop app for model access and edits.",
        );
      const next = {
        ...s,
        title: s.events.length ? s.title : task,
        events: [...s.events, { kind: "user", text: task }, result],
      };
      threads.set(s.id, next);
      return next as T;
    }
    default:
      throw Error("Desktop only");
  }
}
