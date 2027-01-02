// Served from a read-only project snapshot inside networkless Chromium.
async function play() {
  if (!fs.statSync(entry).isFile()) throw Error("Missing HTML entry");
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const origin = "http://127.0.0.1:" + server.address().port;
  const { chromium } = require("/opt/playwright");
  const browser = await chromium.launch({
    executablePath: "/usr/bin/chromium-browser",
    headless: true,
    args: [
      "--no-sandbox",
      "--disable-dev-shm-usage",
      "--disable-gpu",
      "--renderer-process-limit=2",
    ],
  });
  try {
    const page = await browser.newPage({
      viewport: { width: 1280, height: 720 },
      serviceWorkers: "block",
      acceptDownloads: false,
    });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on("pageerror", (e) => {
      if (errors.length < 5) errors.push(e.message.slice(0, 250));
    });
    await page.route("**/*", (route) =>
      new URL(route.request().url()).origin === origin
        ? route.continue()
        : route.abort(),
    );
    const res = await page.goto(
      origin + "/" + entry.split("/").map(encodeURIComponent).join("/"),
      { timeout: 15000 },
    );
    if (!res?.ok()) throw Error("Navigation failed");
    const steps = JSON.parse(raw);
    for (const [op, a, b] of steps) {
      if (new URL(page.url()).origin !== origin)
        throw Error("Unexpected navigation");
      if (op === "point") await page.mouse.click(Number(a), Number(b));
      else if (op === "press") await page.keyboard.press(a);
      else if (op === "type") await page.keyboard.insertText(a);
      else if (op === "scroll") await page.mouse.wheel(0, Number(a));
      else {
        const loc = page.locator("css=" + a);
        if (op === "click") await loc.click();
        else if (op === "fill") await loc.fill(b);
        else if (op === "wait") await loc.waitFor({ state: "visible" });
        else if (op === "expect") {
          await loc.waitFor({ state: "visible" });
          await page.waitForFunction(
            ([sel, text]) =>
              document.querySelector(sel)?.innerText.includes(text),
            [a, b],
          );
        } else throw Error("Unsupported step");
      }
    }
    const result = await page.evaluate(() => ({
      title: document.title.slice(0, 200),
      text: document.body.innerText.slice(0, 8000),
    }));
    console.log(
      JSON.stringify({
        engine: "Playwright",
        passed: steps.length,
        page: result,
        errors,
      }),
    );
    if (errors.length) process.exitCode = 1;
  } finally {
    await browser.close();
    server.close();
  }
}
setTimeout(() => fail(Error("Playwright timeout")), 65000).unref();
play().catch(fail);
