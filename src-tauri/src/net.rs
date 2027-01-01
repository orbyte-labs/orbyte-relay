//! The only network path for external automation. Pin DNS answers for the
//! lifetime of the operation. Never follow redirects, proxies or credentials.
use anyhow::{ensure, Context, Result};
use reqwest::{Client, Url};
use serde_json::Value;
use std::{
    net::{IpAddr, ToSocketAddrs},
    time::Duration,
};

pub fn endpoint(text: &str) -> Result<Url> {
    ensure!(
        text.len() <= 2048
            && text.is_ascii()
            && !text.contains(['\\', '@'])
            && !text.chars().any(|c| c.is_ascii_control() || c == ' '),
        "Invalid HTTPS address"
    );
    let url = Url::parse(text).context("Enter a full HTTPS URL")?;
    ensure!(
        url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none(),
        "Use public HTTPS on port 443 without credentials or fragments"
    );
    let name = url.domain().context("Use a public domain name")?;
    ensure!(
        name.contains('.')
            && !name.ends_with('.')
            && ![".local", ".internal", ".localhost", ".home.arpa"]
                .iter()
                .any(|suffix| name.ends_with(suffix)),
        "Private hosts are disabled"
    );
    Ok(url)
}
fn public(addr: IpAddr) -> bool {
    match addr {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !matches!(a, 0 | 10 | 127 | 224..=255)
                && !v.is_private()
                && !v.is_link_local()
                && !v.is_documentation()
                && !(a == 100 && (64..=127).contains(&b))
                && !(a == 198 && matches!(b, 18 | 19))
                && !(a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            (0x2000..=0x3fff).contains(&a)
                && a != 0x2002
                && a != 0x3fff
                && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
        }
    }
}
pub async fn client(url: &Url) -> Result<Client> {
    let name = url.domain().context("Expected a domain")?.to_owned();
    let host = name.clone();
    let addresses = tokio::time::timeout(
        Duration::from_secs(8),
        tokio::task::spawn_blocking(move || {
            (host.as_str(), 443)
                .to_socket_addrs()
                .map(|r| r.collect::<Vec<_>>())
        }),
    )
    .await???;
    ensure!(
        !addresses.is_empty() && addresses.iter().all(|a| public(a.ip())),
        "Destination must resolve only to public addresses"
    );
    Ok(Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(&name, &addresses)
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(8))
        .build()?)
}
pub fn validate(args: &[String]) -> Result<Url> {
    ensure!(
        args.len() >= 3 && args.iter().all(|s| s.len() <= 16384),
        "Invalid remote request"
    );
    let url = endpoint(&args[1])?;
    match args[0].as_str() {
        "live-browser" => {
            ensure!(args.len() == 3, "Expected URL and browser steps");
            let steps: Vec<Vec<String>> = serde_json::from_str(&args[2])?;
            ensure!(
                steps.len() <= 20
                    && steps.iter().all(|v| match v.as_slice() {
                        [op, sel] => matches!(op.as_str(), "wait" | "click") && !sel.is_empty(),
                        [op, sel, value] =>
                            matches!(op.as_str(), "fill" | "expect")
                                && !sel.is_empty()
                                && (op != "expect" || !value.is_empty()),
                        _ => false,
                    }),
                "Invalid browser steps"
            );
        }
        "remote-mcp" => {
            ensure!(
                url.query().is_none(),
                "Use a token instead of query parameters for MCP"
            );
            ensure!(
                (args.len() == 3 && args[2] == "list")
                    || (args.len() == 5
                        && args[2] == "call"
                        && !args[3].is_empty()
                        && args[3].len() <= 128
                        && serde_json::from_str::<Value>(&args[4])?.is_object()),
                "Expected list or call with tool and JSON object"
            )
        }
        _ => anyhow::bail!("Unsupported remote operation"),
    }
    Ok(url)
}
pub async fn run(url: &Url, args: &[String]) -> Result<String> {
    let client = client(url).await?;
    let text = if args[0] == "live-browser" {
        crate::live::run(client, url, &args[2]).await?
    } else {
        crate::remote::run(client, url, args).await?
    };
    ensure!(text.len() <= 65536, "Remote result too large");
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destination_policy() {
        for s in [
            "http://example.org",
            "https://example.org:123",
            "https://127.0.0.1",
            "https://2130706433",
            "https://[::1]",
            "https://a@b.com",
            "https://bad.local/",
            "https://local",
            "file:///tmp",
        ] {
            assert!(endpoint(s).is_err(), "{s}")
        }
        for s in [
            "127.0.0.1",
            "169.254.169.254",
            "10.0.0.3",
            "100.64.1.1",
            "192.168.0.5",
            "172.16.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "2001:db8::1",
            "fd00::1",
        ] {
            assert!(!public(s.parse().unwrap()), "{s}")
        }
        assert!(public("1.1.1.1".parse().unwrap()));
        assert!(public("2606:4700:4700::1111".parse().unwrap()));
        assert!(validate(
            &["live-browser", "https://example.org", r#"[["eval","bad"]]"#].map(String::from)
        )
        .is_err());
        assert!(validate(
            &["remote-mcp", "https://example.org/?code=test", "list"].map(String::from)
        )
        .is_err());
    }
}
