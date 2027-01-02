// Runs exclusively inside the ephemeral desktop container.
const { spawn, execFileSync } = require("node:child_process");
const fs = require("node:fs");
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
process.env.DISPLAY = ":81";
const dir = fs.mkdtempSync("/tmp/relay-");
process.env.XDG_RUNTIME_DIR = dir;
process.chdir(dir);
const run = (file, ...args) =>
  execFileSync(file, args, {
    timeout: 5000,
    maxBuffer: 1500000,
    stdio: ["ignore", "pipe", "ignore"],
  });
const launch = (file, ...args) => spawn(file, args, { stdio: "ignore" });
const x = (...args) => run("xdotool", ...args);
async function ready(...args) {
  for (let i = 0; i < 80; i++) {
    try {
      if (x(...args).length) return;
    } catch {}
    await delay(100);
  }
  throw Error("Desktop startup failed");
}
async function main() {
  launch(
    "Xvfb",
    ":81",
    "-screen",
    "0",
    "960x600x24",
    "-nolisten",
    "tcp",
    "-noreset",
  );
  await ready("getdisplaygeometry");
  launch("openbox", "--sm-disable");
  await delay(350);
  run("xsetroot", "-solid", "#283444");
  fs.writeFileSync(
    "notes.tcl",
    [
      'wm title . "Relay Notes"',
      "wm geometry . 540x470+40+44",
      'label .title -text "Notes" -font {Noto 16 bold} -anchor w -padx 18 -pady 12 -background white',
      'text .body -wrap word -font {Noto 12} -background white -foreground "#24282e" -borderwidth 0 -padx 18 -pady 8 -undo 1',
      "pack .title -fill x",
      "pack .body -expand 1 -fill both",
      "focus .body",
      "bind .body <<Modified>> {set f [open note.txt w]; puts -nonewline $f [.body get 1.0 end-1c]; close $f; .body edit modified 0}",
    ].join("\n"),
    { flag: "wx", mode: 0o600 },
  );
  launch("xcalc", "-geometry", "272x330+634+44");
  launch("xclock", "-geometry", "115x115+706+420");
  launch("wish", "notes.tcl");
  await ready("search", "--onlyvisible", "--name", "Relay Notes");
  await delay(300);
  x(
    "search",
    "--onlyvisible",
    "--name",
    "Relay Notes",
    "windowactivate",
    "--sync",
  );
  const input = require("node:readline").createInterface({
    input: process.stdin,
  });
  for await (const line of input) {
    const steps = JSON.parse(line);
    for (const [op, a, b] of steps) {
      if (op === "point") x("mousemove", a, b, "click", "1");
      else if (op === "type") x("type", "--delay", "1", "--", a);
      else if (op === "press")
        x(
          "key",
          {
            Enter: "Return",
            Backspace: "BackSpace",
            Space: "space",
            ArrowUp: "Up",
            ArrowDown: "Down",
          }[a] || a,
        );
      else if (op === "scroll")
        x(
          "click",
          "--repeat",
          String(Math.max(1, Math.ceil(Math.abs(Number(a)) / 100))),
          Number(a) < 0 ? "4" : "5",
        );
      else throw Error("Unexpected action");
      await delay(60);
    }
    await delay(140);
    const png = run("maim", "-u", "-f", "png").toString("base64");
    const note = fs.existsSync("note.txt")
      ? fs.readFileSync("note.txt", "utf8").slice(0, 4000)
      : "";
    const focused = x("getactivewindow", "getwindowname")
      .toString()
      .trim()
      .slice(0, 100);
    console.log(JSON.stringify({ png, note, focused }));
  }
  process.exit(0);
}
setTimeout(() => process.exit(0), 900000);
main().catch(() => process.exit(1));
