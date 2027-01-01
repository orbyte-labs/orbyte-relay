// One disposable stdio connection per approved operation.
const { spawn } = require("node:child_process");
const { createInterface } = require("node:readline");
const [entry, op, name, raw] = process.argv.slice(1);
const server = spawn(process.execPath, ["./" + entry], {
  stdio: ["pipe", "pipe", "ignore"],
});
let seq = 0,
  bytes = 0;
const pending = new Map();
const lines = createInterface({ input: server.stdout, crlfDelay: Infinity });
function fail(e) {
  console.error(e.message);
  process.exit(1);
}
server.on("error", fail);
server.stdin.on("error", fail);
server.stdout.on("data", (chunk) => {
  bytes += chunk.length;
  if (bytes > 524288) fail(Error("MCP output limit exceeded"));
});
function send(packet) {
  server.stdin.write(JSON.stringify({ jsonrpc: "2.0", ...packet }) + "\n");
}
lines.on("line", (line) => {
  let obj;
  try {
    obj = JSON.parse(line);
  } catch {
    fail(Error("Invalid MCP JSON"));
  }
  if (!obj || obj.jsonrpc !== "2.0") fail(Error("Invalid MCP envelope"));
  if (typeof obj.method === "string") {
    if (obj.id !== undefined)
      send({
        id: obj.id,
        error: { code: -32601, message: "Client requests disabled" },
      });
    return;
  }
  const reply = pending.get(obj.id);
  if (!reply) fail(Error("Unexpected MCP response"));
  pending.delete(obj.id);
  if (obj.error || !obj.result)
    fail(
      Error(
        "MCP request failed: " +
          String(obj.error?.message || "missing result").slice(0, 200),
      ),
    );
  reply(obj.result);
});
lines.on("close", () => {
  if (pending.size) fail(Error("MCP server disconnected"));
});
function rpc(method, params) {
  const id = ++seq;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    send({ id, method, params });
  });
}
async function main() {
  const info = await rpc("initialize", {
    protocolVersion: "2025-11-25",
    capabilities: {},
    clientInfo: { name: "orbyte-relay", version: "1" },
  });
  if (
    !["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"].includes(
      info.protocolVersion,
    ) ||
    !info.capabilities?.tools
  )
    throw Error("Incompatible MCP tools server");
  send({ method: "notifications/initialized" });
  const tools = new Map();
  let cursor;
  for (let i = 0; i < 8; i++) {
    const page = await rpc("tools/list", cursor ? { cursor } : {});
    if (!Array.isArray(page.tools)) throw Error("Invalid tool list");
    for (const t of page.tools) {
      if (
        typeof t.name !== "string" ||
        !t.inputSchema ||
        tools.has(t.name) ||
        tools.size >= 128
      )
        throw Error("Invalid or duplicate MCP tool");
      tools.set(t.name, t);
    }
    cursor = page.nextCursor;
    if (!cursor) break;
  }
  if (cursor) throw Error("MCP pagination limit");
  if (op === "list") return { tools: [...tools.values()] };
  if (!tools.has(name)) throw Error("Tool was not advertised");
  const result = await rpc("tools/call", { name, arguments: JSON.parse(raw) });
  if (result.isError || !Array.isArray(result.content))
    throw Error("MCP tool failed");
  return {
    content: result.content.filter((item) => item.type === "text"),
    structuredContent: result.structuredContent,
  };
}
setTimeout(() => fail(Error("MCP timeout")), 20000);
main()
  .then((value) => {
    const output = JSON.stringify(value);
    if (Buffer.byteLength(output) > 60000) throw Error("MCP result too large");
    process.stdout.write(output + "\n", () => process.exit(0));
  })
  .catch(fail);
