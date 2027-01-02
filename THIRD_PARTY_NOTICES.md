# Third-party software

The project license covers original Relay code. Each dependency keeps its own license. Review Cargo.lock and package-lock.json for the resolved graph. This development inventory is not a complete binary redistribution notice.

| Component | License or reference |
| --- | --- |
| [Tauri](https://github.com/tauri-apps/tauri), [reqwest](https://github.com/seanmonstar/reqwest), [serde](https://github.com/serde-rs/serde) | MIT or Apache-2.0 |
| [React](https://github.com/facebook/react), [react-markdown](https://github.com/remarkjs/react-markdown), [Tokio](https://github.com/tokio-rs/tokio), [rusqlite](https://github.com/rusqlite/rusqlite) | MIT |
| [Lucide](https://lucide.dev/license) | ISC and MIT notices for inherited Feather icons |
| [jsdiff](https://github.com/kpdecker/jsdiff) | BSD-3-Clause |
| [SQLite](https://sqlite.org/copyright.html) | Public domain |
| WebView2 | [Microsoft distribution terms](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution) |

Playwright is an Apache-2.0 development dependency. Docker images are downloaded separately by digest and retain their upstream licenses.

Codex CLI and Claude Code are optional separate installations. Relay does not include their source, binaries, brand assets or model weights. Before distributing binaries, generate an inventory for the exact target and include the complete applicable notices and license texts.

## Offline voice recognition

Relay bundles unmodified [TinyASR](https://github.com/dkaraush/tinyasr/tree/82df8aaa266baacd80f54f80459028dd24e55b31) WebAssembly and en-ru-uk model files under Apache-2.0 (see LICENSE). See the upstream README for YODAS v3 dataset attribution. The bundled [Silero VAD](https://github.com/snakers4/silero-vad) is distributed under the following terms.

MIT License

Copyright (c) 2020-present Silero Team

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
