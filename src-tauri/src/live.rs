//! Disposable, networkless Chromium. Only this broker can fetch public content.
use crate::{net, terminal};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{Client, Url};
use serde_json::{json, Value};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

fn target(origin: &Url, text: &str) -> Result<Url> {
    let url = net::endpoint(text)?;
    ensure!(
        url.origin() == origin.origin(),
        "Cross-origin request blocked"
    );
    Ok(url)
}
async fn fetch(client: &Client, url: Url, budget: &mut usize, id: &str) -> Result<Value> {
    let mut response = client.get(url).send().await?;
    let status = response.status();

    if !status.is_success() {
        return Ok(json!({"id":id,"status":0}));
    }
    let mime = response
        .headers()
        .get("content-type")
        .and_then(|s| s.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let mut data = vec![];
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            chunk.len() <= *budget && data.len() + chunk.len() <= 4 * 1024 * 1024,
            "Page size limit exceeded"
        );
        *budget -= chunk.len();
        data.extend_from_slice(&chunk)
    }
    Ok(json!({"id":id,"status":status.as_u16(),"mime":mime,"body":STANDARD.encode(data)}))
}
pub async fn run(client: Client, url: &Url, steps: &str) -> Result<String> {
    let cleanup = terminal::Cleanup(format!("relay-{}", uuid::Uuid::new_v4()));
    let mut child = terminal::docker()?
        .arg("run")
        .args(&terminal::FLAGS[1..])
        .args([
            "--pids-limit=256",
            "--name",
            &cleanup.0,
            "orbyte-relay-browser:1",
            "-ec",
            r#"exec "$@""#,
            "relay",
            "node",
            "-e",
            concat!(
                include_str!("../runtime/page.cjs"),
                "\n",
                include_str!("../runtime/browser.cjs")
            ),
            "--",
            url.as_str(),
            steps,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut budget = 12 * 1024 * 1024;
    for n in 0..=64 {
        let mut line = vec![];
        (&mut output)
            .take(65537)
            .read_until(b'\n', &mut line)
            .await?;
        ensure!(
            !line.is_empty() && line.len() <= 65536,
            "Browser failed. Check the runtime, URL and assertions."
        );

        let v: Value = serde_json::from_slice(&line)?;
        if v["passed"].is_u64() && v["page"].is_object() {
            ensure!(
                n > 0 && child.wait().await?.success(),
                "Browser exited unsuccessfully"
            );
            return Ok(v.to_string());
        }
        ensure!(n < 64, "Browser request limit exceeded");
        let id = v["id"].as_str().context("Invalid request")?;
        let requested = target(url, v["fetch"].as_str().context("Missing URL")?)?;
        ensure!(n > 0 || requested == *url, "Unexpected initial URL");
        let mut reply = fetch(&client, requested, &mut budget, id)
            .await
            .map_err(|_| anyhow::anyhow!("Browser fetch failed or exceeded limits"))?
            .to_string();
        reply.push('\n');
        input.write_all(reply.as_bytes()).await?;
    }
    anyhow::bail!("Browser request limit exceeded")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_same_site() {
        let u = net::endpoint("https://example.com/").unwrap();
        assert!(target(&u, "https://example.com/x").is_ok());
        for link in [
            "http://example.com",
            "https://example.com.evil.org",
            "https://example.com@evil.org",
            "https://localhost",
        ] {
            assert!(target(&u, link).is_err())
        }
    }
    #[tokio::test]
    #[ignore]
    async fn live_coding_browser() {
        let args = [
            "live-browser",
            "https://example.com/",
            r#"[["expect","p","documentation examples"]]"#,
        ]
        .map(String::from);
        let url = net::validate(&args).unwrap();
        assert!(net::run(&url, &args)
            .await
            .unwrap()
            .contains("Example Domain"));
    }
}
