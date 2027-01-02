//! Only one reviewed, fixed-purpose Windows UI Automation action is exposed.
use anyhow::{ensure, Result};

fn validate(expression: &str) -> Result<()> {
    ensure!(
        expression.len() <= 17
            && regex::Regex::new(r"\A[0-9]{1,8}[-+*/][0-9]{1,8}\z")?.is_match(expression),
        "Use two integers and one operator, e.g. 12*3"
    );
    Ok(())
}
#[cfg(windows)]
async fn calculate(expression: &str) -> Result<String> {
    use anyhow::Context;
    use std::{path::PathBuf, time::Duration};
    validate(expression)?;
    let root = PathBuf::from(std::env::var_os("SystemRoot").context("Windows unavailable")?);
    ensure!(root.is_absolute(), "Invalid system path");
    let mut cmd =
        tokio::process::Command::new(root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    cmd.current_dir(root.join("System32"))
        .creation_flags(0x08000000)
        .kill_on_drop(true)
        .env_clear();
    for key in [
        "SystemRoot",
        "WINDIR",
        "LOCALAPPDATA",
        "APPDATA",
        "TEMP",
        "TMP",
        "USERPROFILE",
        "ProgramFiles",
        "ProgramData",
    ] {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    cmd.env("RELAY_CALCULATION", expression)
        .env("PATH", root.join("System32"))
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../runtime/calculator.ps1"),
        ]);
    let output = tokio::time::timeout(Duration::from_secs(35), cmd.output()).await??;
    ensure!(output.status.success()&&!output.stdout.is_empty()&&output.stdout.len()<1024,"Could not reach Calculator. Open one Microsoft Calculator window in Standard mode and try again.");
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

#[tauri::command]
pub async fn windows_calculator(expression: String) -> Result<String, String> {
    validate(&expression).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        let choice=rfd::AsyncMessageDialog::new().set_title("Control Windows Calculator?").set_description(format!("Open or reuse Microsoft Calculator, clear its current display and enter {expression} =. Read the result into Relay. This affects the real Windows app and its history.")).set_buttons(rfd::MessageButtons::OkCancel).show().await;
        if choice != rfd::MessageDialogResult::Ok {
            return Err("Cancelled".into());
        }
        calculate(&expression).await.map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    Err("Windows Calculator requires Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closed_grammar() {
        assert!(validate("90/3").is_ok());
        for raw in [
            "",
            "12*3\n",
            "1;2",
            "12*3+4",
            "cat",
            "1e5/2",
            "123456789-1",
            "0+1|x",
        ] {
            assert!(validate(raw).is_err())
        }
    }
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "interactive Windows Calculator test with no prior Calculator window"]
    async fn live_coding_calculator() {
        assert_eq!(
            std::env::var("RELAY_TEST_WINDOWS_CALCULATOR").as_deref(),
            Ok("1"),
            "This test affects the interactive Windows desktop. Run only in a disposable session."
        );
        let result = calculate("12*3").await.unwrap();
        assert!(result.contains("36"), "{result}");
    }
}
