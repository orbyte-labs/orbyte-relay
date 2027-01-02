use anyhow::{ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub name: String,
    pub mime: String,
    pub data: String,
}
impl Attachment {
    pub fn bytes(&self) -> Result<Vec<u8>> {
        Ok(STANDARD.decode(&self.data)?)
    }
}
pub fn validate(files: &[Attachment], provider: &str) -> Result<()> {
    ensure!(
        files.len() <= 6 && files.iter().map(|a| a.data.len()).sum::<usize>() <= 8_400_000,
        "Attach up to six files totaling 6 MiB"
    );
    for a in files {
        let name = a.name.to_ascii_lowercase();
        ensure!(
            !name.is_empty()
                && name.len() < 256
                && !name.starts_with('.')
                && !name.contains(['/', '\\'])
                && !name.chars().any(char::is_control)
                && ![
                    "credential",
                    "secret",
                    "password",
                    "id_rsa",
                    "id_ed25519",
                    ".pem",
                    ".p12",
                    ".key"
                ]
                .iter()
                .any(|v| name.contains(v)),
            "Sensitive or invalid attachment name"
        );
        if a.mime == "text/plain" {
            ensure!(
                !a.data.contains('\0') && a.data.len() <= 64000,
                "Text files are limited to 64 KB"
            );
            continue;
        }
        let pdf = a.mime == "application/pdf";
        ensure!(
            matches!(provider, "OpenAI" | "Anthropic") || (!pdf && provider == "Codex CLI"),
            "Use OpenAI or Anthropic for PDFs and images. Codex CLI also accepts images."
        );
        let bytes = a.bytes()?;
        ensure!(
            bytes.len() <= 4 * 1024 * 1024
                && match a.mime.as_str() {
                    "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                    "image/jpeg" => bytes.starts_with(&[255, 216, 255]),
                    "application/pdf" => bytes.starts_with(b"%PDF-"),
                    _ => false,
                },
            "Expected a PNG, JPEG or PDF up to 4 MiB"
        );
    }
    Ok(())
}
pub fn text(files: &[Attachment]) -> Vec<Value> {
    files
        .iter()
        .filter(|a| a.mime == "text/plain")
        .map(|a| json!({"name":a.name,"text":crate::agent::redact(&a.data)}))
        .collect()
}
pub fn multimodal(body: &mut Value, context: &str, files: &[Attachment], claude: bool) {
    let mut parts = vec![];
    for a in files.iter().filter(|a| a.mime != "text/plain") {
        let pdf = a.mime == "application/pdf";
        let data = format!("data:{};base64,{}", a.mime, a.data);
        parts.push(if claude{json!({"type":if pdf{"document"}else{"image"},"source":{"type":"base64","media_type":a.mime,"data":a.data}})}
 else if pdf{json!({"type":"input_file","filename":a.name,"file_data":data})}
 else{json!({"type":"input_image","image_url":data})});
    }
    if parts.is_empty() {
        return;
    }
    if claude {
        parts.push(json!({"type":"text","text":context}));
        body["messages"][0]["content"] = json!(parts);
    } else {
        parts.push(json!({"type":"input_text","text":context}));
        body["input"] = json!([{"role":"user","content":parts}]);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adapters() {
        let f = vec![Attachment {
            name: "notes.pdf".into(),
            mime: "application/pdf".into(),
            data: STANDARD.encode(b"%PDF-test"),
        }];
        assert!(validate(&f, "OpenAI").is_ok());
        assert!(validate(&f, "Codex CLI").is_err());
        let mut b = json!({});
        multimodal(&mut b, "prompt", &f, false);
        assert_eq!(b["input"][0]["content"][0]["type"], "input_file");
        let mut c = json!({"messages":[{}]});
        multimodal(&mut c, "prompt", &f, true);
        assert_eq!(c["messages"][0]["content"][0]["type"], "document");
    }
    #[test]
    fn reject_secrets() {
        for name in [".env", "key.pem", "../test", "credentials.json"] {
            assert!(validate(
                &[Attachment {
                    name: name.into(),
                    mime: "text/plain".into(),
                    data: "x".into()
                }],
                "OpenAI"
            )
            .is_err())
        }
    }
}
