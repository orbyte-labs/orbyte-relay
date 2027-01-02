import { useEffect, useRef, useState } from "react";

import { Dialog } from "./components";
import { Mic, Square, FileAudio } from "lucide-react";

export function Voice({
  close,
  insert,
  command,
}: {
  command: (intent: string) => void;
  close: () => void;
  insert: (text: string) => void;
}) {
  const [language, select] = useState("en"),
    [audio, source] = useState<Blob>(),
    [status, report] = useState(""),
    [text, edit] = useState(""),
    [busy, lock] = useState(false),
    [recording, record] = useState(false);
  const recorder = useRef<MediaRecorder | null>(null),
    worker = useRef<Worker | null>(null),
    alive = useRef(true),
    timer = useRef<number>(0),
    picker = useRef<HTMLInputElement>(null);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
      clearTimeout(timer.current);
      recorder.current?.stream.getTracks().forEach((track) => track.stop());
      worker.current?.terminate();
    };
  }, []);
  const start = async () => {
    let stream: MediaStream | undefined;
    try {
      lock(true);
      report("");
      stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      if (!alive.current) {
        stream.getTracks().forEach((t) => t.stop());
        return;
      }
      const r = new MediaRecorder(stream);
      recorder.current = r;
      r.ondataavailable = (e) => {
        source(e.data);
        edit("");
      };
      r.onstop = () => {
        clearTimeout(timer.current);
        r.stream.getTracks().forEach((t) => t.stop());
        record(false);
      };
      r.start();
      record(true);
      timer.current = window.setTimeout(() => {
        if (r.state === "recording") r.stop();
      }, 59000);
    } catch {
      stream?.getTracks().forEach((t) => t.stop());
      report(
        "Microphone unavailable. Allow access or choose a short recording.",
      );
    } finally {
      lock(false);
    }
  };
  const intent = text
    .toLowerCase()
    .trim()
    .replace(/[.!?]+$/, "")
    .replace(/^relay,? /, "");
  const commands = [
    "open skills",
    "open automations",
    "open models",
    "plan mode",
    "code mode",
    "light theme",
    "dark theme",
  ];
  const run = async () => {
    lock(true);
    report("Loading bundled TinyASR…");
    try {
      const assets: ArrayBuffer[] = [];
      for (let index = 0; index < 3; index++) {
        const response = await fetch("/speech/" + index + ".bin");
        if (!response.ok) throw Error("Missing speech files. Reinstall Relay.");
        assets.push(await response.arrayBuffer());
        if (!alive.current) return;
      }
      if (!audio || audio.size > 6 * 1024 * 1024)
        throw Error("Choose a recording under 6 MiB.");
      const ctx = new OfflineAudioContext(1, 1, 16000);
      const decoded = await ctx.decodeAudioData(await audio.arrayBuffer());
      if (decoded.duration > 60)
        throw Error("Choose a recording up to one minute long.");
      const pcm = decoded.getChannelData(0).slice();
      if (!alive.current) return;
      report("Transcribing on this device…");
      const w = new Worker(new URL("./speech.worker.ts", import.meta.url), {
        type: "module",
      });
      worker.current = w;
      const transcript = await new Promise<string>((resolve, reject) => {
        timer.current = window.setTimeout(
          () => reject(Error("Transcription timed out.")),
          120000,
        );
        w.onmessage = (e) =>
          e.data.error
            ? reject(Error("Could not process recording."))
            : resolve(e.data.text);
        w.onerror = () => reject(Error("Speech worker unavailable."));
        w.postMessage({ assets, language, pcm }, [...assets, pcm.buffer]);
      });
      edit(transcript);
      report(transcript ? "Review before inserting." : "No speech detected.");
    } catch (e) {
      report(String(e));
    } finally {
      worker.current?.terminate();
      clearTimeout(timer.current);
      lock(false);
    }
  };
  return (
    <Dialog title="Voice input" close={close}>
      <h3>TinyASR</h3>
      <p>
        Audio stays on this device. Only the text you insert becomes part of
        your draft.
      </p>
      <p>
        Try “Open skills”, “Open automations”, “Open models”, “Plan mode”, “Code
        mode”, “Light theme” or “Dark theme”. Review and confirm the recognized
        command.
      </p>
      <label>
        Spoken language
        <select
          value={language}
          disabled={busy || recording}
          onChange={(e) => select(e.target.value)}
        >
          <option value="en">English</option>
          <option value="ru">Russian</option>
          <option value="uk">Ukrainian</option>
        </select>
      </label>
      <div className="row">
        <button
          className="outline"
          disabled={busy}
          onClick={() => (recording ? recorder.current?.stop() : void start())}
        >
          {recording ? (
            <>
              <Square />
              Stop recording
            </>
          ) : (
            <>
              <Mic />
              Record
            </>
          )}
        </button>
        <input
          hidden
          ref={picker}
          type="file"
          accept="audio/*"
          aria-label="Voice file"
          onChange={(e) => {
            source(e.target.files?.[0]);
            edit("");
            report("");
            e.target.value = "";
          }}
        />
        <button
          disabled={busy || recording}
          onClick={() => picker.current?.click()}
        >
          <FileAudio />
          Choose audio
        </button>
      </div>
      <p>
        {recording
          ? "Listening…"
          : audio
            ? "Recording ready"
            : "Up to 60 seconds · 6 MiB"}
      </p>
      <small>Bundled speech model · offline · no API key</small>
      <p role="status">{status}</p>
      {text && (
        <textarea
          aria-label="Transcript"
          className="skillText"
          value={text}
          onChange={(e) => edit(e.target.value)}
        />
      )}
      <footer>
        <button
          disabled={busy || recording || !audio}
          onClick={() => void run()}
        >
          Transcribe
        </button>
        <button
          className="primary"
          disabled={
            busy || recording || !text.trim() || text.trim().startsWith("/")
          }
          onClick={() => insert(text.trim())}
        >
          Insert transcript
        </button>
        {commands.includes(intent) && (
          <button
            disabled={busy || recording}
            className="primary"
            onClick={() => command(intent)}
          >
            Confirm {intent}
          </button>
        )}
      </footer>
    </Dialog>
  );
}
