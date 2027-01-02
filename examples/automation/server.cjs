const lines = require("node:readline").createInterface({
  input: process.stdin,
});
let ready = false;
lines.on("line", (line) => {
  const { id, method, params } = JSON.parse(line);
  if (method === "notifications/initialized") {
    ready = true;
    return;
  }
  let result;
  if (method === "initialize")
    result = {
      protocolVersion: params.protocolVersion,
      capabilities: { tools: {} },
      serverInfo: { name: "checkout", version: "1" },
    };
  else if (ready && method === "tools/list")
    result = {
      tools: [
        {
          name: "subtotal",
          description: "Multiply price by units",
          inputSchema: {
            type: "object",
            properties: {
              price: { type: "number" },
              units: { type: "number" },
            },
            required: ["price", "units"],
          },
        },
      ],
    };
  else if (ready && method === "tools/call" && params.name === "subtotal") {
    const { price, units } = params.arguments;
    result = {
      isError: !Number.isFinite(price * units),
      content: [{ type: "text", text: String(price * units) }],
    };
  }
  console.log(JSON.stringify({ jsonrpc: "2.0", id, result }));
});
