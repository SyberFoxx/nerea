//! Desktop notifications through `notify-send` with fixed options.
//!
//! The title and body are data arguments after `--`, never flags, and no
//! program name comes from the model.

/// Sends one notification. A failure is returned to the caller to explain.
pub fn send(title: &str, body: &str) -> Result<(), String> {
    let output = std::process::Command::new("notify-send")
        .arg("--app-name")
        .arg("Nerea")
        .arg("--")
        .arg(title)
        .arg(body)
        .output()
        .map_err(|err| format!("no pude mostrar el aviso: {err}"))?;

    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        let trimmed = why.trim();
        let shown: String = trimmed.chars().take(200).collect();
        let suffix = if trimmed.chars().count() > 200 { "…" } else { "" };
        return Err(format!("notify-send falló: {shown}{suffix}"));
    }
    Ok(())
}
