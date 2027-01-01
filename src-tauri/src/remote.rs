//! Streamable HTTP MCP client. One short-lived session per approved operation.
use anyhow::{ensure, Context, Result};
use reqwest::{Client, RequestBuilder, Url};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn entry(url: &Url) -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(
        "labs.orbyte.relay.mcp",
        &base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            Sha256::digest(url.as_str()),
        ),
    )?)
}
#[tauri::command]
pub fn mcp_key(endpoint: String, token: Option<String>) -> Result<(), String> {
    let save = || -> Result<()> {
        let url = crate::net::endpoint(&endpoint)?;
        ensure!(url.query().is_none(), "Remove query parameters");
        let key = entry(&url)?;
        if let Some(t) = token {
            ensure!(
                !t.is_empty() && t.len() <= 1024 && t.bytes().all(|b| b.is_ascii_graphic()),
                "Invalid key"
            );
            key.set_password(&t)?;
        } else {
            match key.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => (),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    };
    save().map_err(|_| "Check the endpoint, token and system credential store.".into())
}

struct Session<'a> {
    client: Client,
    url: &'a Url,
    token: Option<String>,
    session: Option<String>,
    version: Option<String>,
}
impl Session<'_> {
    fn headers(&self, mut r: RequestBuilder) -> RequestBuilder {
        if let Some(t) = &self.token {
            r = r.bearer_auth(t)
        }
        if let Some(s) = &self.session {
            r = r.header("mcp-session-id", s)
        }
        if let Some(v) = &self.version {
            r = r.header("mcp-protocol-version", v)
        }
        r
    }
    async fn send(&mut self, id: u32, method: &str, params: Value) -> Result<Value> {
        let mut req = json!({"jsonrpc":"2.0","method":method,"params":params});
        if id != 0 {
            req["id"] = json!(id)
        }
        let mut res = self
            .headers(self.client.post(self.url.clone()))
            .header("Accept", "application/json, text/event-stream")
            .json(&req)
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("MCP connection failed"))?;
        ensure!(
            res.status().is_success(),
            "MCP returned HTTP {}",
            res.status()
        );
        if id == 0 {
            return Ok(Value::Null);
        }
        if id == 1 {
            if let Some(h) = res.headers().get("mcp-session-id") {
                let value = h.to_str()?;
                ensure!(
                    !value.is_empty()
                        && value.len() <= 512
                        && value.bytes().all(|b| b.is_ascii_graphic()),
                    "Invalid MCP session"
                );
                self.session = Some(value.into());
            }
        }
        let mime = res
            .headers()
            .get("content-type")
            .context("Missing MCP content type")?
            .to_str()?
            .split(';')
            .next()
            .unwrap()
            .trim()
            .to_ascii_lowercase();
        ensure!(
            matches!(mime.as_str(), "text/event-stream" | "application/json"),
            "Unsupported MCP response"
        );
        let mut bytes = Vec::new();
        let mut sse = Events::default();
        let mut size = 0;
        while let Some(chunk) = res.chunk().await? {
            size += chunk.len();
            ensure!(size <= 1_048_576, "MCP response limit exceeded");
            if mime == "text/event-stream" {
                if let Some(v) = sse.push(&chunk, id)? {
                    return checked(v, id);
                }
            } else {
                bytes.extend_from_slice(&chunk)
            }
        }
        checked(
            serde_json::from_slice(&bytes).context("Missing MCP result")?,
            id,
        )
    }
    async fn operation(&mut self, args: &[String]) -> Result<String> {
        let init=self.send(1,"initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"orbyte-relay","version":env!("CARGO_PKG_VERSION")}})).await?;
        let version = init["protocolVersion"]
            .as_str()
            .context("Missing protocol version")?;
        ensure!(
            matches!(version, "2025-11-25" | "2025-06-18" | "2025-03-26"),
            "Unsupported MCP version"
        );
        self.version = Some(version.into());
        self.send(0, "notifications/initialized", json!({})).await?;
        let mut params = json!({});
        let mut tools = vec![];
        for id in 2..10 {
            let page = self.send(id, "tools/list", params).await?;
            let items = page["tools"].as_array().context("Missing tools")?;
            ensure!(tools.len() + items.len() <= 128, "Too many MCP tools");
            for tool in items {
                let name = tool["name"].as_str().context("Missing tool name")?;
                if args[2] == "call" && name == args[3] {
                    let result=self.send(10,"tools/call",json!({"name":name,"arguments":serde_json::from_str::<Value>(&args[4])?})).await?;
                    ensure!(
                        result["isError"] != true && result["content"].is_array(),
                        "MCP tool failed"
                    );
                    return Ok(result.to_string());
                }
                tools.push(json!({"name":name,"description":tool["description"],"inputSchema":tool["inputSchema"]}));
            }
            let Some(cursor) = page["nextCursor"].as_str().filter(|v| !v.is_empty()) else {
                ensure!(args[2] == "list", "Tool not advertised by this server");
                return Ok(json!({"tools":tools}).to_string());
            };
            params = json!({"cursor":cursor});
        }
        anyhow::bail!("MCP pagination limit reached")
    }
}
fn checked(v: Value, id: u32) -> Result<Value> {
    ensure!(
        v["jsonrpc"] == "2.0"
            && v["id"] == id
            && v.get("error").is_none()
            && v["result"].is_object(),
        "Invalid or failed MCP response"
    );
    Ok(v["result"].clone())
}
#[derive(Default)]
struct Events {
    line: Vec<u8>,
    data: Vec<u8>,
}
impl Events {
    fn push(&mut self, chunk: &[u8], id: u32) -> Result<Option<Value>> {
        for &b in chunk {
            if b != b'\n' {
                self.line.push(b);
                continue;
            }
            if self.line.last() == Some(&b'\r') {
                self.line.pop();
            }
            if self.line.is_empty() && !self.data.is_empty() {
                let v: Value = serde_json::from_slice(&self.data)?;
                self.data.clear();
                if v["id"] == id && v.get("method").is_none() {
                    return Ok(Some(v));
                }
            } else if let Some(data) = self.line.strip_prefix(b"data:") {
                self.data.extend_from_slice(data);
                self.data.push(b'\n');
            }
            self.line.clear()
        }
        Ok(None)
    }
}
pub async fn run(client: Client, url: &Url, args: &[String]) -> Result<String> {
    let token = match entry(url)?.get_password() {
        Ok(v) => Some(v),
        Err(keyring::Error::NoEntry) => None,
        Err(_) => anyhow::bail!("Credential store unavailable"),
    };
    let mut s = Session {
        client,
        url,
        token,
        session: None,
        version: None,
    };
    let result = s.operation(args).await;
    if s.session.is_some() {
        let _ = s
            .headers(s.client.delete(url.clone()))
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await;
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fragmented_events() {
        let mut stream = Events::default();
        let mut result = None;
        for b in ": hello\r\n\r\ndata: {\"method\":\"ping\"}\n\ndata: {\"jsonrpc\":\"2.0\",\"id\":3,\r\ndata: \"result\":{\"text\":\"é\"}}\r\n\r\n".bytes(){result=stream.push(&[b],3).unwrap()}
        let v = result.unwrap();
        assert!(checked(v.clone(), 2).is_err());
        assert_eq!(checked(v, 3).unwrap()["text"], "é");
    }
    #[tokio::test]
    #[ignore]
    async fn live_coding_remote_mcp() {
        let args = [
            "remote-mcp",
            "https://learn.microsoft.com/api/mcp",
            "call",
            "microsoft_docs_search",
            r#"{"query":"Azure Functions"}"#,
        ]
        .map(String::from);
        let url = crate::net::validate(&args).unwrap();
        let mut s = Session {
            client: crate::net::client(&url).await.unwrap(),
            url: &url,
            token: None,
            session: None,
            version: None,
        };
        assert!(s
            .operation(&args)
            .await
            .unwrap()
            .contains("learn.microsoft.com"));
    }

    #[tokio::test]
    async fn session_headers_and_pagination() {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            net::TcpListener,
            time::Duration,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!("http://{}/mcp", listener.local_addr().unwrap())).unwrap();
        let server = std::thread::spawn(move || {
            for (i, method) in [
                "initialize",
                "notifications/initialized",
                "tools/list",
                "tools/list",
                "tools/call",
            ]
            .iter()
            .enumerate()
            {
                let (mut conn, _) = listener.accept().unwrap();
                conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut reader = BufReader::new(&conn);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut headers).unwrap() > 0)
                }
                let headers = headers.to_ascii_lowercase();
                assert!(headers.contains("authorization: bearer fixture"));
                assert_eq!(headers.contains("mcp-session-id: example"), i > 0);
                assert_eq!(headers.contains("mcp-protocol-version: 2025-06-18"), i > 0);
                let n = headers
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length: "))
                    .unwrap()
                    .parse()
                    .unwrap();
                let mut body = vec![0; n];
                reader.read_exact(&mut body).unwrap();
                let req: Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(req["method"], *method);
                let result = match i {
                    0 => json!({"protocolVersion":"2025-06-18"}),
                    1 => {
                        assert!(req.get("id").is_none());
                        write!(conn,"HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                        continue;
                    }
                    2 => json!({"tools":[],"nextCursor":"next"}),
                    3 => {
                        assert_eq!(req["params"]["cursor"], "next");
                        json!({"tools":[{"name":"demo"}]})
                    }
                    _ => {
                        assert_eq!(req["params"]["name"], "demo");
                        json!({"content":[{"type":"text","text":"success"}]})
                    }
                };
                let data = json!({"jsonrpc":"2.0","id":req["id"],"result":result}).to_string();
                write!(conn,"HTTP/1.1 200 OK\r\nMcp-Session-Id: example\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",data.len(),data).unwrap();
            }
        });
        let mut s = Session {
            url: &url,
            client: Client::builder()
                .timeout(Duration::from_secs(5))
                .no_proxy()
                .build()
                .unwrap(),
            token: Some("fixture".into()),
            session: None,
            version: None,
        };
        let args = ["remote-mcp", url.as_str(), "call", "demo", "{}"].map(String::from);
        assert!(s.operation(&args).await.unwrap().contains("success"));
        server.join().unwrap();
    }
}
