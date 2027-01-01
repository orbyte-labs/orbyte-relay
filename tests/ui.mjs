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
  await button("Models").click();
  await page.getByText("Relay settings").waitFor();
  await page.locator("input[type=checkbox]").first().uncheck();
  await page.locator("select").selectOption("Anthropic");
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
  assert.deepEqual(errors, []);
  console.log(
    "Passed: attachments, sensitive-name filtering, Plan, Agent, themes, providers, browser key lockout, sandbox settings, folder import, preview, read, search, new thread.",
  );
} finally {
  await browser?.close();
  await server.close();
}
