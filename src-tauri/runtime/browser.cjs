// Headless browser over private DevTools pipes. Serve only the disposable snapshot.
const { spawn } = require("node:child_process");
const http = require("node:http"),
  fs = require("node:fs"),
  path = require("node:path");
const [entry, raw] = process.argv.slice(1);
const root = process.cwd();
const server = http.createServer((req, res) => {
  try {
    const file = path.resolve(
      root,
      "." + decodeURIComponent(new URL(req.url, "http://localhost").pathname),
    );
    const mime = {
      ".html": "text/html",
      ".js": "text/javascript",
      ".mjs": "text/javascript",
      ".css": "text/css",
      ".json": "application/json",
      ".png": "image/png",
      ".svg": "image/svg+xml",
      ".jpg": "image/jpeg",
      ".woff2": "font/woff2",
    }[path.extname(file)];
    if (!mime || !file.startsWith(root + "/") || !fs.statSync(file).isFile())
      throw Error();
    res.setHeader("Content-Type", mime);
    fs.createReadStream(file)
      .on("error", () => res.destroy())
      .pipe(res);
  } catch {
    res.writeHead(404).end();
  }
});
function fail(e) {
  console.error(e.message);
  process.exit(1);
}
const chrome = spawn(
  "chromium-browser",
  [
    "--headless",
    "--no-sandbox",
    "--disable-gpu",
    "--renderer-process-limit=2",
    "--disable-dev-shm-usage",
    "--disable-background-networking",
    "--disable-extensions",
    "--no-first-run",
    "--user-data-dir=/tmp/browser",
    "--remote-debugging-pipe",
    "about:blank",
  ],
  { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] },
);
chrome.on("error", fail);
chrome.on("exit", () => fail(Error("Chromium exited")));
let serial = 0,
  sessionId,
  buffer = "";
const pending = new Map();
chrome.stdio[3].on("error", fail);
chrome.stdio[4].setEncoding("utf8").on("data", (data) => {
  buffer += data;
  if (buffer.length > 2000000) fail(Error("Browser response limit"));
  while (buffer.includes("\0")) {
    const i = buffer.indexOf("\0");
    const msg = JSON.parse(buffer.slice(0, i));
    buffer = buffer.slice(i + 1);
    if (msg.method === "Fetch.requestPaused") {
      const { request, requestId } = msg.params;
      if (request.method !== "GET" || new URL(request.url).origin !== origin)
        void rpc("Fetch.failRequest", {
          requestId,
          errorReason: "BlockedByClient",
        });
      else console.log(JSON.stringify({ fetch: request.url, id: requestId }));
      continue;
    }
    if (!pending.has(msg.id)) continue;
    const resolve = pending.get(msg.id);
    pending.delete(msg.id);
    if (msg.error) fail(Error(msg.error.message));
    resolve(msg.result);
  }
});
function rpc(method, params = {}) {
  const id = ++serial;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    chrome.stdio[3].write(
      JSON.stringify({ id, method, params, sessionId }) + "\0",
    );
  });
}
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
function act(origin, action, selector, value) {
  if (location.origin !== origin || document.readyState !== "complete")
    return false;
  const el = document.querySelector(selector);
  if (!el) return false;
  if (action === "click") el.click();
  else if (action === "fill") {
    el.focus();
    el.value = value;
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  } else if (action === "expect")
    return (el.innerText || el.textContent || "").includes(value);
  else if (action !== "wait") throw Error("Unknown action");
  return true;
}
let origin;
async function main() {
  const live = entry.startsWith("https://");
  if (live) {
    origin = new URL(entry).origin;
    require("node:readline")
      .createInterface({ input: process.stdin })
      .on("line", (line) => {
        const { id, status, mime, body } = JSON.parse(line);
        if (!status)
          void rpc("Fetch.failRequest", {
            requestId: id,
            errorReason: "BlockedByClient",
          });
        else
          void rpc("Fetch.fulfillRequest", {
            requestId: id,
            responseCode: status,
            responseHeaders: [{ name: "Content-Type", value: mime }],
            body,
          });
      });
  } else {
    await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
    if (!fs.statSync(entry).isFile()) throw Error("Missing entry");
    origin = "http://127.0.0.1:" + server.address().port;
  }
  const { targetId } = await rpc("Target.createTarget", { url: "about:blank" });
  sessionId = (await rpc("Target.attachToTarget", { targetId, flatten: true }))
    .sessionId;
  if (live) await rpc("Fetch.enable", { patterns: [{ urlPattern: "*" }] });
  const nav = await rpc("Page.navigate", {
    url: live
      ? entry
      : origin + "/" + entry.split("/").map(encodeURIComponent).join("/"),
  });
  if (nav.errorText) throw Error(nav.errorText);
  const steps = JSON.parse(raw);
  for (const step of [["wait", "body"], ...steps]) {
    const expression =
      "(" + act.toString() + ")(..." + JSON.stringify([origin, ...step]) + ")";
    let ok = false;
    for (let i = 0; i < 60; i++) {
      const v = await rpc("Runtime.evaluate", {
        expression,
        returnByValue: true,
      });
      if (v.result.value === true) {
        ok = true;
        break;
      }
      await delay(75);
    }
    if (!ok) throw Error("Check failed: " + JSON.stringify(step));
  }
  const v = await rpc("Runtime.evaluate", {
    expression:
      "JSON.stringify({title:document.title.slice(0,200),text:document.body.innerText.slice(0,8000)})",
    returnByValue: true,
  });
  process.stdout.write(
    JSON.stringify({ passed: steps.length, page: JSON.parse(v.result.value) }) +
      "\n",
    () => process.exit(0),
  );
}
setTimeout(() => fail(Error("Browser timeout")), 65000);
main().catch(fail);
