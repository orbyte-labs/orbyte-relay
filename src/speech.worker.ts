// TinyASR file ABI. A disposable worker owns one recording and model instance.
async function unpack(data: ArrayBuffer) {
  const stream = new Blob([data])
    .stream()
    .pipeThrough(new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}
async function transcribe({
  assets,
  pcm,
  language,
}: {
  assets: ArrayBuffer[];
  pcm: Float32Array;
  language: string;
}) {
  const { instance } = await WebAssembly.instantiate(assets[0], {
    env: { now: () => performance.now() / 1000 },
  });
  const x = instance.exports as unknown as Record<
    string,
    (...args: number[]) => number
  > & { memory: WebAssembly.Memory };
  const heap = () => new Uint8Array(x.memory.buffer);
  function copy(bytes: Uint8Array) {
    const address = x.tinyasr_alloc(bytes.length);
    if (!address) throw Error();
    heap().set(bytes, address);
    return address;
  }
  const model = await unpack(assets[2]),
    vad = await unpack(assets[1]);
  const err = x.tinyasr_alloc(512);
  const m = x.tinyasr_load(
    copy(model),
    model.length,
    copy(vad),
    vad.length,
    err,
    512,
  );
  if (!m) throw Error();
  const f = x.tinyasr_file_new(
    m,
    copy(new TextEncoder().encode(language + "\0")),
    1,
    err,
    512,
  );
  if (!f) throw Error();
  const output: string[] = [];
  function drain() {
    for (let ptr; (ptr = x.tinyasr_file_next(f));) {
      const bytes = heap(),
        end = bytes.indexOf(0, ptr);
      if (end < ptr || end - ptr > 65536) throw Error();
      const words: { text: string; join: boolean }[] = JSON.parse(
        new TextDecoder().decode(bytes.subarray(ptr, end)),
      );
      output.push(
        words
          .map((word, i) => (i && !word.join ? " " : "") + word.text)
          .join(""),
      );
    }
  }
  for (let offset = 0; offset < pcm.length; offset += 80000) {
    const part = pcm.subarray(offset, offset + 80000);
    const ptr = copy(
      new Uint8Array(part.buffer, part.byteOffset, part.byteLength),
    );
    x.tinyasr_file_push(f, ptr, part.length);
    x.tinyasr_dealloc(ptr, part.byteLength);
    drain();
  }
  x.tinyasr_file_finish(f);
  drain();
  x.tinyasr_file_free(f);
  return output.join(" ").trim();
}
self.onmessage = (e) => {
  void transcribe(e.data)
    .then((text) => self.postMessage({ text }))
    .catch(() => self.postMessage({ error: true }));
};
export {};
