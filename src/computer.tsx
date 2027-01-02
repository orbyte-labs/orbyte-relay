import { invoke, isTauri } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { Monitor, RefreshCcw, Power } from "lucide-react";
type Screen = { png: string; focused: string; note: string };
export function Computer({ insert }: { insert: (text: string) => void }) {
  const [host, windows] = useState(false),
    [expression, enter] = useState("12*3"),
    [result, display] = useState("");
  const [screen, show] = useState<Screen>(),
    [error, fail] = useState(""),
    [text, write] = useState(""),
    [busy, lock] = useState(false),
    [log, record] = useState<string[][]>([]);
  const live = useRef(false);
  const release = () => {
    if (live.current) {
      live.current = false;
      void invoke("desktop", { action: "stop", steps: [] }).catch(() => {});
    }
  };
  useEffect(() => () => release(), []);
  async function send(step?: string[]) {
    if (busy) return;
    lock(true);
    fail("");
    try {
      live.current = true;
      const frame = await invoke<Screen>("desktop", {
        action: screen ? "step" : "start",
        steps: step ? [step] : [],
      });
      if (live.current) {
        show(frame);
        if (step) {
          record((prev) => [...prev, step]);
          if (step[0] === "type") write("");
        }
      }
    } catch (e) {
      fail(String(e));
      release();
      show(undefined);
      record([]);
    } finally {
      lock(false);
    }
  }
  function stop() {
    release();
    show(undefined);
    record([]);
    write("");
  }
  return (
    <div className="computer">
      <h2>Computer use</h2>
      <div className="row">
        <button
          className={!host ? "selected" : ""}
          disabled={busy}
          onClick={() => {
            windows(false);
            fail("");
          }}
        >
          Isolated Linux
        </button>
        <button
          className={host ? "selected" : ""}
          disabled={busy || !!screen}
          onClick={() => {
            windows(true);
            fail("");
          }}
        >
          Windows Calculator
        </button>
      </div>
      {host ? (
        <div className="createJob">
          <h2>Windows Calculator · Experimental</h2>
          <p>
            This controls Microsoft Calculator on your computer. It clears the
            current display and records the calculation in Windows history. Use
            one visible Calculator window in Standard mode.
          </p>
          <label>
            Calculation
            <input
              maxLength={17}
              value={expression}
              onChange={(e) => {
                enter(e.target.value);
                display("");
              }}
            />
          </label>
          <p>
            Use two numbers of up to eight digits with +, −, * or /. The Windows
            confirmation shows the exact calculation.
          </p>
          <button
            className="primary"
            disabled={
              !isTauri() ||
              busy ||
              !/^[0-9]{1,8}[-+*/][0-9]{1,8}$/.test(expression)
            }
            onClick={async () => {
              lock(true);
              display("");
              fail("");
              try {
                display(
                  await invoke<string>("windows_calculator", { expression }),
                );
              } catch (e) {
                fail(String(e));
              } finally {
                lock(false);
              }
            }}
          >
            {busy ? "Waiting for Calculator…" : "Review calculation"}
          </button>
          {result && <p role="status">{result}</p>}
        </div>
      ) : (
        <>
          <p>
            Control a temporary Linux desktop with Notes, Calculator and Clock.
            It has no network, project folder or connection to your system
            clipboard. Install desktop under Settings → Sandbox first.
          </p>
          {!screen ? (
            <button
              disabled={!isTauri() || busy}
              className="primary"
              onClick={() => void send()}
            >
              <Monitor />
              {busy ? "Starting…" : "Start desktop"}
            </button>
          ) : (
            <>
              <div className="row">
                <strong>{screen.focused}</strong>
                <div className="spacer" />
                <button disabled={busy} onClick={() => void send()}>
                  <RefreshCcw />
                  Refresh
                </button>
                <button onClick={stop}>
                  <Power />
                  End session
                </button>
              </div>
              <button
                className="remoteScreen"
                aria-label="Click on virtual screen"
                disabled={busy}
                onClick={(e) => {
                  const rect = e.currentTarget.getBoundingClientRect();
                  void send([
                    "point",
                    String(
                      Math.floor(((e.clientX - rect.left) * 960) / rect.width),
                    ),
                    String(
                      Math.floor(((e.clientY - rect.top) * 600) / rect.height),
                    ),
                  ]);
                }}
              >
                <img
                  draggable={false}
                  alt="Virtual Linux desktop"
                  src={"data:image/png;base64," + screen.png}
                />
              </button>
              <div className="row">
                <input
                  aria-label="Desktop text"
                  placeholder="Text to type into the focused app"
                  value={text}
                  maxLength={512}
                  onChange={(e) => write(e.target.value)}
                />
                <button
                  className="primary"
                  disabled={busy || !text || /[^\x20-\x7e]/.test(text)}
                  onClick={() => void send(["type", text])}
                >
                  Type
                </button>
              </div>
              <div className="row">
                {[
                  "Tab",
                  "Enter",
                  "Backspace",
                  "Escape",
                  "Space",
                  "ArrowUp",
                  "ArrowDown",
                ].map((key) => (
                  <button
                    key={key}
                    disabled={busy}
                    onClick={() => void send(["press", key])}
                  >
                    {key}
                  </button>
                ))}
              </div>
              <p>
                Click the image to interact. Screens refresh after each action.
                Sessions expire after 5 minutes idle or 15 minutes total.
                Leaving this tab discards the desktop.
              </p>
              {log.length > 0 && (
                <details>
                  <summary>Recorded actions · {log.length}</summary>
                  <pre>{JSON.stringify(log, null, 2)}</pre>
                  <p>
                    Replay starts a fresh desktop. Typed text will appear in the
                    thread. Review and remove sensitive data first.
                  </p>
                  <button
                    disabled={
                      busy ||
                      log.length > 20 ||
                      JSON.stringify(log).length > 4096
                    }
                    onClick={() =>
                      insert(
                        "/run " +
                          JSON.stringify(["computer", JSON.stringify(log)]),
                      )
                    }
                  >
                    Add replay to composer
                  </button>
                </details>
              )}
            </>
          )}
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}
