import { useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  FileText,
  Image,
  Paperclip,
  X,
  ArrowUpRight,
  Container,
  Check,
  Download,
  RefreshCcw,
} from "lucide-react";
import Markdown from "react-markdown";

export type Upload = { name: string; mime: string; data: string };
export function safePath(name: string) {
  return name
    .split("/")
    .every(
      (part) =>
        !/^\.|^(node_modules|target|build|dist|coverage|vendor|__pycache__|id_rsa|id_ed25519)$|password|secret|credential|\.(key|pem|p12|pfx|sqlite|db)$/i.test(
          part,
        ),
    );
}
export async function readUpload(file: File): Promise<Upload> {
  if (!safePath(file.name))
    throw Error("Excluded file. Remove private files and secrets.");
  if (["image/png", "image/jpeg", "application/pdf"].includes(file.type)) {
    if (file.size > 4194304) throw Error("Images and PDFs must be under 4 MiB");
    const url = await new Promise<string>((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(String(r.result));
      r.onerror = reject;
      r.readAsDataURL(file);
    });
    return { name: file.name, mime: file.type, data: url.split(",")[1] };
  }
  if (file.size > 64000) throw Error("Attach text or code files up to 64 KB");
  const data = new TextDecoder("utf-8", { fatal: true }).decode(
    await file.arrayBuffer(),
  );
  if (data.includes("\0")) throw Error("Unsupported file type");
  return { name: file.name, mime: "text/plain", data };
}
export function Attachments({
  files,
  remove,
}: {
  files: Upload[];
  remove: (i: number) => void;
}) {
  const [inspect, view] = useState<number>();
  if (!files.length) return null;
  const file = inspect === undefined ? undefined : files[inspect];
  return (
    <div className="attachments">
      {files.map((a, i) => (
        <div className="attached" key={i}>
          <button
            aria-label={"Preview " + a.name}
            title={"Preview " + a.name}
            onClick={() => view(inspect === i ? undefined : i)}
          >
            {a.mime.startsWith("image") ? <Image /> : <FileText />}
            <span>{a.name}</span>
          </button>
          <button
            aria-label={"Remove " + a.name}
            onClick={() => {
              view(undefined);
              remove(i);
            }}
          >
            <X />
          </button>
        </div>
      ))}
      {file && (
        <div className="filepeek">
          {file.mime.startsWith("image") ? (
            <img
              alt={file.name}
              src={"data:" + file.mime + ";base64," + file.data}
            />
          ) : file.mime === "text/plain" ? (
            <pre>{file.data}</pre>
          ) : (
            <small>
              <Paperclip />
              PDF · {Math.ceil((file.data.length * 0.75) / 1024)} KB
            </small>
          )}
        </div>
      )}
    </div>
  );
}
export function Plan({
  value,
  implement,
}: {
  value: string;
  implement: (s: string) => void;
}) {
  const [text, edit] = useState(value),
    [editing, toggle] = useState(false);
  return (
    <div className="planCard">
      <header>
        <strong>Implementation plan</strong>
        <div className="spacer" />
        <button onClick={() => toggle(!editing)}>
          {editing ? "Preview" : "Edit plan"}
        </button>
      </header>
      {editing ? (
        <textarea
          value={text}
          onChange={(e) => edit(e.target.value)}
          rows={8}
        />
      ) : (
        <Markdown
          skipHtml
          components={{
            img: () => null,
            a: ({ children }) => <span>{children}</span>,
          }}
        >
          {text}
        </Markdown>
      )}
      <footer>
        <button
          className="primary"
          disabled={!text.trim()}
          onClick={() => implement(text)}
        >
          Use plan in Agent
          <ArrowUpRight />
        </button>
      </footer>
    </div>
  );
}
export function Runtimes() {
  const [images, set] = useState<[string, string, boolean][]>([]),
    [busy, working] = useState(""),
    [error, report] = useState("");
  const check = async (tool?: string) => {
    working(tool || "Checking");
    report("");
    try {
      if (tool) await invoke("install_runtime", { tool });
      set(await invoke("inventory"));
    } catch (e) {
      report(String(e));
    } finally {
      working("");
    }
  };
  return (
    <div className="runtimes">
      <div className="row">
        <Container />
        Sandbox images
        <div className="spacer" />
        <button disabled={!isTauri() || !!busy} onClick={() => check()}>
          <RefreshCcw />
          {busy || "Check Docker"}
        </button>
      </div>
      {images.map(([id, digest, ready]) => (
        <div className="row" title={digest} key={id}>
          {id}
          <div className="spacer" />
          {ready ? (
            <small>
              <Check />
              Ready
            </small>
          ) : (
            <button disabled={!!busy} onClick={() => check(id)}>
              <Download />
              Download
            </button>
          )}
        </div>
      ))}
      <p>
        Desktop and Browser build from a pinned Node image and Alpine packages.
        Install Browser before Playwright. Other images download from Docker
        Hub. Commands use a disposable Linux snapshot with no network or host
        mounts. Docker Desktop must be running.
      </p>
      {error && <p className="warning">{error}</p>}
    </div>
  );
}
