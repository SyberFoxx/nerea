use std::{env, fs, path::Path, process::Command};

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).current_dir(repo).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Embeds the commit this binary was built from, so an installed copy can tell
/// whether the rolling release points at something newer. CI passes it in
/// `NEREA_BUILD_COMMIT`; a local build asks git.
fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let repo = Path::new(&manifest_dir).parent().map(Path::to_path_buf);
    println!("cargo:rerun-if-env-changed=NEREA_BUILD_COMMIT");

    let commit = env::var("NEREA_BUILD_COMMIT")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| repo.as_deref().and_then(|root| git(root, &["rev-parse", "HEAD"])))
        .unwrap_or_default();
    println!("cargo:rustc-env=NEREA_BUILD_COMMIT={}", commit.trim());

    if let Some(root) = repo.as_deref() {
        let head = root.join(".git").join("HEAD");
        if head.is_file() {
            println!("cargo:rerun-if-changed={}", head.display());
            if let Ok(text) = fs::read_to_string(&head)
                && let Some(target) = text.trim().strip_prefix("ref:")
            {
                let reference = root.join(".git").join(target.trim());
                if reference.is_file() {
                    println!("cargo:rerun-if-changed={}", reference.display());
                }
            }
            let packed = root.join(".git").join("packed-refs");
            if packed.is_file() {
                println!("cargo:rerun-if-changed={}", packed.display());
            }
        }
    }

    tauri_build::build();
}
