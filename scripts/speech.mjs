// Build-time only. Only verified, fixed-revision artifacts enter the bundle.
import { constants } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import {
  open,
  readFile,
  mkdir,
  copyFile,
  mkdtemp,
  rename,
  rm,
  lstat,
} from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
const manifest = JSON.parse(
  await readFile(new URL("./speech.json", import.meta.url), "utf8"),
);
const revision = "82df8aaa266baacd80f54f80459028dd24e55b31";
const files = [
  "web/tinyasr.wasm",
  "models/silero_vad.onnx.gz",
  "models/en-ru-uk.tzf.gz",
];
if (manifest.revision !== revision || manifest.assets.length !== files.length)
  throw Error("Unexpected speech manifest");
const dir = fileURLToPath(new URL("../public/speech/", import.meta.url));
await mkdir(dir, { recursive: true });
if (!(await lstat(dir)).isDirectory()) throw Error("Invalid speech cache");
for (const [i, source] of files.entries()) {
  const { size, sha256, source: expected } = manifest.assets[i];
  if (
    source !== expected ||
    !Number.isSafeInteger(size) ||
    size <= 0 ||
    size > 35000000
  )
    throw Error("Invalid speech manifest");
  const dest = join(dir, i + ".bin");
  const valid = async (path) => {
    const file = await open(
      path,
      constants.O_RDONLY |
        (constants.O_NOFOLLOW ?? 0) |
        (constants.O_NONBLOCK ?? 0),
    ).catch((err) => {
      if (err.code === "ENOENT") return null;
      throw err;
    });
    if (!file) return false;
    try {
      const info = await file.stat();
      return (
        info.isFile() &&
        info.size === size &&
        createHash("sha256")
          .update(await file.readFile())
          .digest("hex") === sha256
      );
    } finally {
      await file.close();
    }
  };
  if (await valid(dest)) continue;
  // Keep incomplete downloads outside public/ and on the same filesystem for atomic rename.
  const tmp = await mkdtemp(
    fileURLToPath(new URL("../.speech-", import.meta.url)),
  );
  try {
    const staging = join(tmp, "asset");
    const url =
      "https://raw.githubusercontent.com/dkaraush/tinyasr/" +
      revision +
      "/" +
      source;
    execFileSync(
      process.platform === "win32"
        ? join(process.env.SystemRoot, "System32", "curl.exe")
        : "/usr/bin/curl",
      [
        "--disable",
        "--fail",
        "--silent",
        "--show-error",
        "--proto",
        "=https",
        "--max-time",
        "180",
        "--retry",
        "2",
        "--max-filesize",
        "35000000",
        "--output",
        staging,
        url,
      ],
      { timeout: 560000, windowsHide: true },
    );
    if (!(await valid(staging))) throw Error("Integrity failure for " + source);
    await rename(staging, dest);
  } finally {
    await rm(tmp, { recursive: true, force: true });
  }
}
for (const name of ["LICENSE", "THIRD_PARTY_NOTICES.md"])
  await copyFile(new URL("../" + name, import.meta.url), join(dir, name));
console.log("Verified TinyASR, English/Russian/Ukrainian model and Silero VAD");
