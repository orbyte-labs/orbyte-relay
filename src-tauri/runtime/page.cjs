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
