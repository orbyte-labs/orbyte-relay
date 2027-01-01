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
