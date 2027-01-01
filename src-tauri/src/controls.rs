use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub steps: Option<u32>,
    pub tokens: Option<u64>,
}
impl Limits {
    pub fn validate(&self, provider: &str) -> Result<u32> {
        let n = self.steps.unwrap_or(16);
        ensure!((1..=64).contains(&n), "Choose 1 to 64 model calls");
        if let Some(cap) = self.tokens {
            ensure!((1..=10_000_000).contains(&cap), "Invalid token budget");
            ensure!(
                matches!(provider, "OpenAI" | "Anthropic"),
                "Token budgets require OpenAI or Anthropic API usage reporting"
            );
        }
        Ok(n)
    }
    pub fn charge(&self, total: &mut u64, usage: Option<&Value>) -> Result<()> {
        let Some(cap) = self.tokens else {
            return Ok(());
        };
        let v = usage.context("Provider omitted usage. Task stopped.")?;
        for key in [
            "input_tokens",
            "output_tokens",
            "cache_creation_input_tokens",
            "cache_read_input_tokens",
        ] {
            if key.starts_with("cache_") && v.get(key).is_none() {
                continue;
            }
            *total = total.saturating_add(v[key].as_u64().context("Missing token count")?);
        }
        ensure!(
            *total <= cap,
            "Token budget exceeded after provider response. Staged edits discarded."
        );
        Ok(())
    }
}
pub struct Pause(watch::Sender<bool>);
impl Default for Pause {
    fn default() -> Self {
        Self(watch::channel(false).0)
    }
}
impl Pause {
    pub fn set(&self, paused: bool) {
        self.0.send_replace(paused);
    }
    pub async fn checkpoint(
        &self,
        cancel: &CancellationToken,
        send: &impl Fn(Value),
    ) -> Result<()> {
        ensure!(!cancel.is_cancelled(), "Cancelled");
        let mut rx = self.0.subscribe();
        if *rx.borrow_and_update() {
            send(serde_json::json!({"type":"phase","text":"Paused"}));
            tokio::select! {biased;_=cancel.cancelled()=>anyhow::bail!("Cancelled"),result=rx.wait_for(|p| !*p)=>{result?;}}
            send(serde_json::json!({"type":"phase","text":"Resuming"}));
        }
        Ok(())
    }
}
#[derive(Debug, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hunk {
    pub find: String,
    pub replacement: String,
}
pub fn patch(text: &str, hunks: &[Hunk]) -> Result<String> {
    ensure!(
        (1..=32).contains(&hunks.len()),
        "Provide 1 to 32 replacements"
    );
    let mut edits = Vec::new();
    for h in hunks {
        ensure!(!h.find.is_empty(), "Empty match");
        let start = text.find(&h.find).context("Patch target missing")?;
        ensure!(Some(start) == text.rfind(&h.find), "Ambiguous patch target");
        edits.push((start, start + h.find.len(), &h.replacement));
    }
    edits.sort_unstable_by_key(|e| e.0);
    let mut out = text.to_owned();
    let mut boundary = text.len();
    for (start, end, replacement) in edits.into_iter().rev() {
        ensure!(end <= boundary, "Overlapping patch targets");
        out.replace_range(start..end, replacement);
        boundary = start;
    }
    ensure!(
        out.len() <= 131072 && !out.contains('\0'),
        "Invalid patch result"
    );
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn pause_resume_cancel() {
        let p = Pause::default();
        let c = CancellationToken::new();
        p.set(true);
        let f = p.checkpoint(&c, &|_| {});
        tokio::pin!(f);
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(10), &mut f)
                .await
                .is_err()
        );
        p.set(false);
        f.await.unwrap();
        p.set(true);
        c.cancel();
        assert!(p.checkpoint(&c, &|_| {}).await.is_err());
    }
    #[test]
    fn atomic_hunks() {
        let h = |f: &str, r: &str| Hunk {
            find: f.into(),
            replacement: r.into(),
        };
        assert_eq!(
            patch("a 🔵 c", &[h("c", "x"), h("a", "c")]).unwrap(),
            "c 🔵 x"
        );
        assert!(patch("aaa", &[h("aa", "x")]).is_err());
        assert!(patch("abc", &[h("ab", "1"), h("bc", "2")]).is_err());
        assert!(patch("abc", &[h("a", "1"), h("z", "2")]).is_err());
    }
    #[test]
    fn usage_is_cumulative() {
        let b = Limits {
            steps: Some(2),
            tokens: Some(10),
        };
        assert!(b.validate("Codex CLI").is_err());
        let mut t = 0;
        let v = serde_json::json!({"input_tokens":2,"output_tokens":2,"cache_read_input_tokens":2});
        b.charge(&mut t, Some(&v)).unwrap();
        assert_eq!(t, 6);
        assert!(b.charge(&mut t, Some(&v)).is_err());
        assert!(b.charge(&mut 0, None).is_err());
    }
}
