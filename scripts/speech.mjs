// Build-time only. Tauri embeds the verified files from dist in the executable.
import { createHash } from "node:crypto";
import { readFile, writeFile, mkdir, copyFile } from "node:fs/promises";
const { revision, assets } = JSON.parse(
  await readFile(new URL("./speech.json", import.meta.url), "utf8"),
);
const dir = new URL("../public/speech/", import.meta.url);
await mkdir(dir, { recursive: true });
for (const [i, { source, size, sha256 }] of assets.entries()) {
  const dest = new URL(i + ".bin", dir);
  const valid = (b) =>
    b.length === size &&
    createHash("sha256").update(b).digest("hex") === sha256;
  if (valid(await readFile(dest).catch(() => Buffer.alloc(0)))) continue;
  const url =
    "https://raw.githubusercontent.com/dkaraush/tinyasr/" +
    revision +
    "/" +
    source;
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const response = await fetch(url, {
        redirect: "error",
        signal: AbortSignal.timeout(180000),
      });
      if (!response.ok) throw Error("HTTP " + response.status);
      const parts = [];
      let total = 0;
      for await (const b of response.body) {
        total += b.length;
        if (total > size) throw Error("Oversize asset");
        parts.push(b);
      }
      const data = Buffer.concat(parts);
      if (!valid(data))
        throw Error("Speech asset verification failed for " + source);
      await writeFile(dest, data);
      break;
    } catch (e) {
      if (attempt === 2) throw e;
    }
  }
}
for (const name of ["LICENSE", "THIRD_PARTY_NOTICES.md"])
  await copyFile(new URL("../" + name, import.meta.url), new URL(name, dir));
console.log("Verified TinyASR, English/Russian/Ukrainian model and Silero VAD");
