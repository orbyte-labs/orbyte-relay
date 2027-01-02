import { chromium } from "playwright";
import { preview } from "vite";
import { strict as assert } from "node:assert";
import { resolve } from "node:path";
import { mkdir } from "node:fs/promises";
const server = await preview({
  preview: { host: "127.0.0.1", port: 4397, strictPort: true },
});
let browser;
try {
  browser = await chromium.launch({
    channel: process.env.CI ? undefined : "chrome",
    headless: true,
  });
  const page = await browser.newPage({
    viewport: { width: 1350, height: 860 },
  });
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  const dir = "output/qa";
  await mkdir(dir, { recursive: true });
  const shot = (name) => page.screenshot({ path: dir + "/" + name + ".png" });
  const button = (name) => page.getByRole("button", { name, exact: true });
  await page.goto("http://127.0.0.1:4397/");
  await shot("dark");
  await button("Skills").click();
  await shot("skills");
  await page.getByText("Fix GitHub Actions", { exact: true }).click();
  await page.getByText(/openai\/skills/).waitFor();
  await button("Close").click();
  await button("Paste text").click();
  await page.getByLabel("Name", { exact: true }).fill("Test pasted prompt");
  await page.getByLabel("Instructions").fill("Read this project");
  await button("Save skill").click();
  await page.getByText("Test pasted prompt").click();
  await button("Remove").click();
  await button("Confirm removal").click();
  await button("New skill").click();
  await page.getByLabel("Name", { exact: true }).fill("Test routine");
  await page.getByLabel("Instructions").fill("Review the entry point");
  await button("Save skill").click();
  await button("Back to thread").click();
  await page.keyboard.press("Control+Shift+P");
  await page.getByPlaceholder("Find a workflow or skill").fill("Test routine");
  await page.keyboard.press("Enter");
  await page.getByLabel("Instructions").waitFor();
  await button("Close").click();
  await page.getByText("Test routine").click();
  await button("Remove").click();
  await button("Confirm removal").click();
  const choose = page.locator(".import-skill input");
  await choose.setInputFiles({
    name: "invalid.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        name: "Bad",
        mode: "agent",
        version: 1,
        prompt: " /run node test.js",
      }),
    ),
  });
  await page.getByText(/Invalid skill/).waitFor();
  await choose.setInputFiles("examples/skills/regression.relay.json");
  await page.locator(".library select").selectOption("agent");
  await button("Insert into composer").click();
  assert.match(
    await page.locator(".composer textarea").inputValue(),
    /Trace the reported/,
  );
  await page.locator(".composer textarea").fill("");
  await button("Plan").click();
  await page.getByText("What should we plan?").waitFor();
  await page
    .locator("input[type=file]:not([webkitdirectory])")
    .setInputFiles("examples/checkout/receipt.txt");
  await button("Preview receipt.txt").click();
  await page.getByText(/A shop orders three boxes/).waitFor();
  await page.mouse.move(3, 3);
  await shot("plan");
  await button("Remove receipt.txt").click();
  await page.locator("input[type=file]:not([webkitdirectory])").setInputFiles({
    name: ".env",
    mimeType: "text/plain",
    buffer: Buffer.from("invalid"),
  });
  await page.getByText(/Excluded file/).click();
  await button("Agent").click();
  await button("Light theme").click();
  await page.mouse.move(3, 3);
  await shot("light");
  await button("Automations").click();
  await shot("automations");
  await button("New automation").click();
  assert(await button("Schedule").isDisabled());
  await button("Computer").click();
  assert(await button("Start desktop").isDisabled());
  await button("Worktrees").click();
  assert(await button("Create worktree").isDisabled());
  await button("MCP").click();
  await page.getByLabel("Tool name").fill("subtotal");
  await page.getByLabel("JSON arguments").fill("[]");
  await button("Add to composer").click();
  await page.getByRole("alert").waitFor();
  await page.getByLabel("JSON arguments").fill('{"price":12,"units":3}');
  await button("Use in schedule").click();
  assert.match(
    await page.getByLabel("Command arguments").inputValue(),
    /subtotal/,
  );
  await button("Browser").click();
  await page.getByLabel("Browser engine").selectOption("playwright");
  await button("+ Add step").click();
  await button("Add to composer").click();
  await page.getByRole("alert").waitFor();
  await button("Remove step 4").click();
  await page.getByLabel("Value 1").fill("4");
  await page.getByLabel("Value 3").fill("48");
  await page.getByRole("alert").waitFor({ state: "hidden" });
  await page.mouse.move(1, 1);
  await shot("browser-check");
  await button("Add to composer").click();
  assert.match(
    await page.locator(".composer textarea").inputValue(),
    /playwright.*calculate/,
  );
  await page.locator(".composer textarea").fill("");
  await button("Automations").click();
  await button("Browser").click();
  await button("Live website").click();
  assert.equal(await button("Use in schedule").count(), 0);
  await page.getByLabel("Page URL").fill("http://example.com/");
  await button("Add to composer").click();
  await page.getByRole("alert").waitFor();
  await page.getByLabel("Page URL").fill("https://example.com/");
  await button("Add to composer").click();
  assert.match(
    await page.locator(".composer textarea").inputValue(),
    /live-browser/,
  );
  await page.locator(".composer textarea").fill("");
  await button("Automations").click();
  await button("MCP").click();
  await button("Remote HTTPS").click();
  assert(await button("Save token").isDisabled());
  await button("Add to composer").click();
  assert.match(
    await page.locator(".composer textarea").inputValue(),
    /remote-mcp/,
  );
  await page.locator(".composer textarea").fill("");
  await button("Models").click();
  await page.getByText("Relay settings").waitFor();
  await page.getByRole("button", { name: /OpenAI API key/ }).click();
  await shot("providers");
  await page.getByRole("button", { name: /Anthropic API key/ }).click();
  assert(await page.locator("input[type=password]").isDisabled());
  await button("Sandbox").click();
  await page.getByText("Sandbox images").waitFor();
  await button("Cancel").click();
  await page
    .locator("input[webkitdirectory]")
    .setInputFiles(resolve("examples/checkout"));
  await button("Code").click();
  await button("price.cjs").click();
  await page.getByText(/return unitPrice/).waitFor();
  await button("Add to session").click();
  await page.locator("details").first().waitFor();
  await page.locator(".composer textarea").fill("/search subtotal");
  await button("Send task").click();
  await page.locator("details").nth(1).waitFor();
  await page.locator("summary").last().click();
  await shot("project");
  await button("Dark theme").click();
  await page.setViewportSize({ width: 940, height: 620 });
  await shot("compact");
  await button("Task limits").click();
  await page.getByLabel("Maximum model calls").fill("6");
  await button("Apply limits").click();
  assert.match(await button("Task limits").innerText(), /6 calls/);
  await button("Fork here").first().click();
  await page.waitForFunction(
    () => document.querySelectorAll(".thread details").length === 1,
  );
  await button("New thread").click();
  await button("Plan").click();
  await page.getByText("What should we plan?").waitFor();
  // Simulate the native transport only in this second page. Rust tests
  // exercise the actual persistence, worktree and container implementations.
  const native = await browser.newPage();
  native.setDefaultTimeout(10000);
  native.on("pageerror", (e) => errors.push(String(e)));
  await native.addInitScript(() => {
    const thread = {
      id: "demo",
      title: "Demo",
      root: "demo",
      status: "Ready",
      events: [],
      provider: "Ollama",
      model: "test",
      local: true,
    };
    let jobs = [],
      background = false;
    window.isTauri = true;
    window.__TAURI_INTERNALS__ = {
      metadata: {
        currentWindow: { label: "tree-demo" },
        currentWebview: { label: "tree-demo" },
      },
      async invoke(cmd, p) {
        if (cmd === "credential") return false;
        if (cmd === "session" && p.id === "demo") return thread;
        if (cmd === "history") return [thread];
        if (cmd === "inspect") return { name: "demo", root: "demo", files: [] };
        if (cmd === "background_status") return background;
        if (cmd === "set_background") {
          background = p.enabled;
          return;
        }
        if (cmd === "desktop")
          return p.action === "stop"
            ? null
            : { focused: "Relay Notes", png: "", note: "" };
        if (cmd === "schedules") return structuredClone(jobs);
        if (cmd === "add_schedule" && p.id === "demo") {
          jobs = [{ ...p, id: "job", enabled: true, status: "Scheduled" }];
          return;
        }
        if (cmd === "manage_schedule") {
          if (p.action === "delete") jobs = [];
          else jobs[0].enabled = p.action !== "pause";
          return;
        }
        if (cmd === "new_worktree") return "local/worktrees/demo";
        throw Error("Unexpected desktop request " + cmd);
      },
    };
  });
  await native.goto("http://127.0.0.1:4397/");
  const clickNative = (name) =>
    native.getByRole("button", { name, exact: true }).click();
  await native.getByRole("button", { name: "Code", exact: true }).waitFor();
  // Exercise bundled WebAssembly and both model assets on every CI run.
  const wav = Buffer.alloc(32044);
  wav.write("RIFF");
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(16000, 24);
  wav.writeUInt32LE(32000, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write("data", 36);
  wav.writeUInt32LE(32000, 40);
  await clickNative("Voice input");
  await native
    .getByLabel("Voice file")
    .setInputFiles({ name: "silence.wav", mimeType: "audio/wav", buffer: wav });
  await clickNative("Transcribe");
  await native.getByText("No speech detected.").waitFor({ timeout: 60000 });
  await native
    .getByRole("dialog")
    .getByRole("button", { name: "Close" })
    .click();
  if (process.env.RELAY_VOICE_TEST) {
    await clickNative("Voice input");
    await native.getByLabel("Voice file").setInputFiles("output/asr/test.wav");
    await clickNative("Transcribe");
    await native
      .getByRole("status")
      .filter({ hasText: "Review before inserting" })
      .waitFor({ timeout: 60000 });
    await clickNative("Insert transcript");
    const words = await native.locator(".composer textarea").inputValue();
    console.log("Synthetic voice", words);
    assert.match(words, /review.*code.*test/i);
    await clickNative("Voice input");
    await native
      .getByLabel("Voice file")
      .setInputFiles("output/asr/command.wav");
    await clickNative("Transcribe");
    await native
      .getByRole("button", { name: "Confirm open skills" })
      .click({ timeout: 60000 });
    await native.getByText("Inspired by GitHub").waitFor();
    await clickNative("Back to thread");
  }
  await clickNative("Models");
  await native.getByRole("button", { name: /NVIDIA Nemotron/ }).click();
  assert.equal(
    await native.getByLabel("Model ID").inputValue(),
    "nemotron-3-nano",
  );
  await native.getByRole("button", { name: /OpenAI API key/ }).click();
  assert(!(await native.getByLabel("Local-only mode").isChecked()));
  assert(await native.locator("input[type=password]").isEnabled());
  await native.locator("input[type=password]").fill("fixture");
  assert(await native.getByRole("button", { name: "Use OpenAI" }).isDisabled());
  await native.getByRole("button", { name: /Anthropic API key/ }).click();
  assert.equal(await native.locator("input[type=password]").inputValue(), "");
  await clickNative("Cancel");
  await clickNative("Automations");

  const worker = native.getByLabel("Run schedules after closing Relay");
  await worker.check();
  await worker.uncheck();
  await clickNative("New automation");
  await native.getByLabel("Repeat").selectOption("900");
  await native.locator("form").getByRole("checkbox").check();
  await clickNative("Schedule");
  await clickNative("Pause");
  await clickNative("Resume");
  await clickNative("Remove");
  await clickNative("Computer");
  await clickNative("Windows Calculator");
  await native.getByLabel("Calculation", { exact: true }).fill("1+2+3");
  assert(
    await native
      .getByRole("button", { name: "Review calculation" })
      .isDisabled(),
  );
  await clickNative("Isolated Linux");
  await clickNative("Start desktop");
  await native.getByLabel("Desktop text").fill("Fixture");
  await clickNative("Type");
  await native.getByText(/Recorded actions/).click();
  await native
    .getByText(/Fixture/)
    .first()
    .waitFor();
  await clickNative("End session");
  await clickNative("Worktrees");
  await native.getByRole("checkbox").check();
  await clickNative("Create worktree");
  await native.getByText("Created local/worktrees/demo").waitFor();
  await native.close();
  assert.deepEqual(errors, []);
  console.log(
    "Passed: automations, MCP input validation, browser step editing, attachments, sensitive-name filtering, Plan, Agent, themes, providers, browser key lockout, sandbox settings, folder import, preview, read, search, new thread.",
  );
} finally {
  await browser?.close();
  await server.close();
}
