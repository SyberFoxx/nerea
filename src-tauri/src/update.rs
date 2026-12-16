//! Updating Nerea.
//!
//! Two worlds, one entry. A binary running from the checkout pulls the branch
//! and rebuilds the release binary; an installed binary reads the rolling
//! release manifest published from `main`, downloads the new binary, verifies
//! its sha256 and replaces itself atomically. Neither applies anything until
//! he clicks.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Where CI publishes the rolling build of `main` (`.github/workflows/rolling.yml`).
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/SyberFoxx/nerea/releases/download/rolling/latest.json";

const MANIFEST_TIMEOUT: Duration = Duration::from_secs(8);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);
/// A binary is a few dozen megabytes; anything past this is not Nerea.
const MAX_BINARY_BYTES: u64 = 250 * 1024 * 1024;

/// Commit this binary was built from, embedded by `build.rs`.
pub const BUILD_COMMIT: &str = match option_env!("NEREA_BUILD_COMMIT") {
    Some(commit) => commit,
    None => "",
};

/// The rolling-release manifest fetched from GitHub.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    pub commit: String,
    pub asset_url: String,
    pub sha256: String,
    #[serde(default)]
    pub built_at: String,
}

/// What the UI needs to decide whether to offer the update entry.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatus {
    pub current: String,
    pub commit: String,
    /// `checkout` (pulls and rebuilds) or `release` (downloads and replaces).
    pub mode: &'static str,
    pub repo: Option<PathBuf>,
    pub branch: String,
    pub upstream: String,
    pub behind: usize,
    pub dirty: bool,
    /// Something newer exists, in either mode.
    pub available: bool,
    /// Short commit of the version on offer, in release mode.
    pub latest: String,
    /// True only when applying the update is safe and expected to work.
    pub can_update: bool,
    /// Why the offered update cannot be applied, when it cannot.
    pub note: Option<String>,
}

fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

fn short(commit: &str) -> String {
    commit.trim().chars().take(7).collect()
}

/// The checkout this binary lives in, if it is a development run.
///
/// An installed copy has no `.git` above it; the compile-time path is not
/// consulted on purpose, because a binary compiled on this machine and copied
/// to `~/.local/bin` must still behave as an installed copy.
fn repo_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    for ancestor in exe.ancestors().skip(1) {
        if ancestor.join(".git").exists() {
            return Some(ancestor.to_path_buf());
        }
    }
    None
}

/// Whether this process runs from a repository checkout.
pub fn is_checkout() -> bool {
    repo_root().is_some()
}

fn checkout_status(repo: PathBuf) -> UpdateStatus {
    // Best effort: without a network the local information still helps.
    let _ = git(&repo, &["fetch", "--quiet", "--prune"]);

    match git(&repo, &["status", "--porcelain=v1", "--branch"]) {
        Some(output) => parse(&output, repo),
        None => base_status("checkout", "no pude leer el estado del repo"),
    }
}

fn release_status() -> UpdateStatus {
    let mut status = base_status("release", "no pude consultar las actualizaciones");
    match fetch_manifest() {
        Ok(manifest) => {
            status.note = None;
            status.available = update_available(&manifest, BUILD_COMMIT, &version());
            status.latest = short(&manifest.commit);
            status.can_update = status.available;
        }
        Err(err) => {
            status.note = Some(err);
        }
    }
    status
}

fn base_status(mode: &'static str, note: &str) -> UpdateStatus {
    UpdateStatus {
        current: version(),
        commit: short(BUILD_COMMIT),
        mode,
        repo: None,
        branch: String::new(),
        upstream: String::new(),
        behind: 0,
        dirty: false,
        available: false,
        latest: String::new(),
        can_update: false,
        note: Some(note.to_owned()),
    }
}

pub fn status() -> UpdateStatus {
    match repo_root() {
        Some(repo) => checkout_status(repo),
        None => release_status(),
    }
}

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).current_dir(repo).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Full stderr when a command fails, so the panel can show why.
fn explain(output: &std::process::Output) -> String {
    let text = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if text.is_empty() {
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    } else {
        text
    }
}

/// Parses `git status --porcelain=v1 --branch`.
///
/// The first line is the branch header (`## main...origin/main [behind 2]`);
/// every other non-empty line is a change in the working tree.
fn parse(output: &str, repo: PathBuf) -> UpdateStatus {
    let mut lines = output.lines();
    let header = lines.next().unwrap_or_default().trim_start_matches("## ");

    let behind = header
        .find("behind ")
        .and_then(|start| {
            header[start + 7..]
                .split(|character: char| !character.is_ascii_digit())
                .find(|part| !part.is_empty())
        })
        .and_then(|count| count.parse::<usize>().ok())
        .unwrap_or(0);

    let (branch, upstream) = match header.split_once("...") {
        Some((branch, rest)) => (
            branch.to_owned(),
            rest.split_whitespace().next().unwrap_or_default().to_owned(),
        ),
        None => (header.split_whitespace().next().unwrap_or_default().to_owned(), String::new()),
    };

    let dirty = lines.any(|line| !line.trim().is_empty());
    let available = behind > 0;

    UpdateStatus {
        current: version(),
        commit: short(BUILD_COMMIT),
        mode: "checkout",
        repo: Some(repo),
        branch,
        upstream,
        behind,
        dirty,
        available,
        latest: String::new(),
        can_update: available && !dirty,
        note: (available && dirty).then(|| "hay cambios sin commitear".to_owned()),
    }
}

/// Fast half of the checkout update: refuses on a dirty tree, then fast-forwards.
pub fn pull() -> Result<String, String> {
    let repo = repo_root().ok_or("this build has no checkout to update from")?;

    if status().dirty {
        return Err("hay cambios sin commitear en el repo; no toco nada".to_owned());
    }

    let pull = Command::new("git")
        .args(["pull", "--ff-only"])
        .current_dir(&repo)
        .output()
        .map_err(|err| err.to_string())?;
    if !pull.status.success() {
        return Err(format!("git pull falló: {}", explain(&pull)));
    }

    Ok(String::from_utf8_lossy(&pull.stdout).trim().to_owned())
}

/// Slow half of the checkout update: rebuild the release binary. A failure
/// leaves the old one in place.
pub fn build() -> Result<(), String> {
    let repo = repo_root().ok_or("this build has no checkout to update from")?;

    let build = Command::new("cargo")
        .args(["build", "--release", "-p", "nerea-desktop"])
        .current_dir(&repo)
        .output()
        .map_err(|err| err.to_string())?;
    if !build.status.success() {
        return Err(format!("cargo build falló: {}", explain(&build)));
    }

    Ok(())
}

/// Applies whichever update this copy of the app uses. For the headless dev
/// aid; the UI path emits progress events between the steps.
pub fn apply() -> Result<(), String> {
    match repo_root() {
        Some(_) => {
            pull()?;
            build()
        }
        None => apply_release(),
    }
}

/// Validates and parses one manifest. Everything wrong is refused before any
/// download starts.
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let manifest: Manifest =
        serde_json::from_str(text).map_err(|err| format!("el manifiesto no es válido: {err}"))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

fn validate_manifest(manifest: &Manifest) -> Result<(), String> {
    let parsed = reqwest::Url::parse(manifest.asset_url.trim())
        .map_err(|err| format!("el enlace de descarga no es válido: {err}"))?;
    match parsed.scheme() {
        "https" | "http" => {}
        other => return Err(format!("solo descargo por http o https, no «{other}»")),
    }
    if manifest.commit.trim().len() < 7 {
        return Err("el manifiesto no trae un commit".to_owned());
    }
    let sha = manifest.sha256.trim();
    if sha.len() != 64 || !sha.chars().all(|character| character.is_ascii_hexdigit()) {
        return Err("el manifiesto no trae un sha256 válido".to_owned());
    }
    Ok(())
}

fn manifest_url() -> String {
    std::env::var("NEREA_UPDATE_MANIFEST")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_MANIFEST_URL.to_owned())
}

fn http_client(timeout: Duration) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent(concat!("nerea/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|err| format!("no pude preparar la pedida: {err}"))
}

fn fetch_manifest() -> Result<Manifest, String> {
    fetch_manifest_from(&manifest_url())
}

fn fetch_manifest_from(url: &str) -> Result<Manifest, String> {
    let response = http_client(MANIFEST_TIMEOUT)?
        .get(url)
        .send()
        .map_err(|err| format!("no pude consultar las actualizaciones: {err}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("el servidor de actualizaciones respondió {status}"));
    }
    let text = response.text().map_err(|err| format!("no pude leer el manifiesto: {err}"))?;
    parse_manifest(&text)
}

fn same_commit(one: &str, other: &str) -> bool {
    let one = one.trim().to_ascii_lowercase();
    let other = other.trim().to_ascii_lowercase();
    if one.is_empty() || other.is_empty() {
        return false;
    }
    if one == other {
        return true;
    }
    let (short, long) = if one.len() <= other.len() { (&one, &other) } else { (&other, &one) };
    short.len() >= 7 && long.starts_with(short)
}

fn version_tuple(version: &str) -> (u64, u64, u64) {
    let mut parts = version
        .trim()
        .trim_start_matches('v')
        .split(|character: char| !character.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

/// Whether the manifest offers something this build does not already have.
pub fn update_available(manifest: &Manifest, current_commit: &str, current_version: &str) -> bool {
    if !manifest.commit.trim().is_empty() && !current_commit.trim().is_empty() {
        return !same_commit(&manifest.commit, current_commit);
    }
    version_tuple(&manifest.version) > version_tuple(current_version)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Downloads a release binary to `dest` and verifies its sha256 while it is
/// written. Anything wrong removes `dest`.
fn download_verified(url: &str, dest: &Path, expected_sha: &str) -> Result<(), String> {
    let cleanup = |message: String| {
        let _ = fs::remove_file(dest);
        message
    };

    let response = http_client(DOWNLOAD_TIMEOUT)?
        .get(url)
        .send()
        .map_err(|err| cleanup(format!("no pude bajar la versión nueva: {err}")))?;
    let status = response.status();
    if !status.is_success() {
        return Err(cleanup(format!("la descarga respondió {status}")));
    }

    let mut file = File::create(dest)
        .map_err(|err| cleanup(format!("no pude escribir en «{}»: {err}", dest.display())))?;
    let mut hasher = Sha256::new();
    let mut reader = response.take(MAX_BINARY_BYTES + 1);
    let mut buffer = [0u8; 64 * 1024];
    let mut total: u64 = 0;

    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|err| cleanup(format!("corté la descarga: {err}")))?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > MAX_BINARY_BYTES {
            return Err(cleanup(format!(
                "la descarga pasó el límite de {} MiB",
                MAX_BINARY_BYTES / (1024 * 1024)
            )));
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])
            .map_err(|err| cleanup(format!("no pude guardar la descarga: {err}")))?;
    }

    if total == 0 {
        return Err(cleanup("la descarga vino vacía".to_owned()));
    }
    file.sync_all()
        .map_err(|err| cleanup(format!("no pude asegurar la descarga: {err}")))?;
    drop(file);

    let got = hex(&hasher.finalize());
    let expected = expected_sha.trim();
    if !got.eq_ignore_ascii_case(expected) {
        return Err(cleanup(format!(
            "el sha256 no coincide: esperaba {expected} y bajó {got}"
        )));
    }
    Ok(())
}

fn replace_binary(temp: &Path, target: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(temp, fs::Permissions::from_mode(0o755))
        .map_err(|err| format!("no pude hacer ejecutable la versión nueva: {err}"))?;

    fs::rename(temp, target).map_err(|err| {
        format!(
            "no pude reemplazar «{}»: {err}. Si está instalada fuera de tu carpeta, instalala en ~/.local/bin para que se actualice",
            target.display()
        )
    })
}

/// Downloads the rolling release, verifies it and replaces this executable.
/// The running process keeps using the old inode until it restarts.
pub fn apply_release() -> Result<(), String> {
    let manifest = fetch_manifest()?;
    if !update_available(&manifest, BUILD_COMMIT, &version()) {
        return Err("ya tengo la última versión".to_owned());
    }

    let exe = std::env::current_exe()
        .map_err(|err| format!("no sé dónde estoy instalada: {err}"))?;
    let dir = exe
        .parent()
        .ok_or_else(|| "el binario no tiene una carpeta donde reemplazarse".to_owned())?;
    let temp = dir.join(format!(".nerea-desktop.{}.new", std::process::id()));

    let result = download_verified(&manifest.asset_url, &temp, &manifest.sha256)
        .and_then(|()| replace_binary(&temp, &exe));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        net::TcpListener,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn status_of(output: &str) -> UpdateStatus {
        parse(output, PathBuf::from("/tmp/nerea"))
    }

    fn manifest() -> Manifest {
        Manifest {
            version: "0.14.1".to_owned(),
            commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
            asset_url: "https://example.invalid/nerea-desktop".to_owned(),
            sha256: "a".repeat(64),
            built_at: String::new(),
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let dir = std::env::temp_dir().join(format!("nerea-update-{name}-{}-{stamp}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn serve_once(body: Vec<u8>, content_type: &str) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().expect("mock address");
        let content_type = content_type.to_owned();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 2048];
                let _ = stream.read(&mut request);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });
        (format!("http://{addr}/latest.json"), handle)
    }

    #[test]
    fn a_clean_branch_behind_upstream_can_update() {
        let status = status_of("## main...origin/main [behind 3]\n");
        assert_eq!(status.branch, "main");
        assert_eq!(status.upstream, "origin/main");
        assert_eq!(status.behind, 3);
        assert!(!status.dirty);
        assert!(status.can_update);
        assert!(status.available);
        assert_eq!(status.mode, "checkout");
    }

    #[test]
    fn a_dirty_tree_blocks_the_update() {
        let status = status_of("## main...origin/main [behind 2]\n M src-tauri/src/lib.rs\n");
        assert_eq!(status.behind, 2);
        assert!(status.dirty);
        assert!(!status.can_update);
        assert_eq!(status.note.as_deref(), Some("hay cambios sin commitear"));
    }

    #[test]
    fn up_to_date_reports_nothing_to_do() {
        let status = status_of("## main...origin/main\n");
        assert_eq!(status.behind, 0);
        assert!(!status.can_update);
        assert!(!status.available);
    }

    #[test]
    fn a_branch_without_upstream_does_not_crash() {
        let status = status_of("## feature\n");
        assert_eq!(status.branch, "feature");
        assert_eq!(status.upstream, "");
        assert_eq!(status.behind, 0);
        assert!(!status.can_update);
    }

    #[test]
    fn ahead_and_behind_together_only_counts_behind() {
        let status = status_of("## main...origin/main [ahead 1, behind 4]\n");
        assert_eq!(status.behind, 4);
        assert!(status.can_update);
    }

    #[test]
    fn a_manifest_round_trips_and_refuses_broken_fields() {
        let text = serde_json::to_string(&manifest()).expect("serialize");
        let parsed = parse_manifest(&text).expect("valid manifest");
        assert_eq!(parsed, manifest());

        assert!(parse_manifest("not json").is_err());
        assert!(parse_manifest(r#"{"version":"1","commit":"deadbeefcafe","asset_url":"ftp://x/y","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#).is_err());
        assert!(parse_manifest(r#"{"version":"1","commit":"deadbeefcafe","asset_url":"https://x/y","sha256":"zz"}"#).is_err());
        assert!(parse_manifest(r#"{"version":"1","commit":"abc","asset_url":"https://x/y","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#).is_err());
    }

    #[test]
    fn commit_comparison_handles_full_short_and_missing_ids() {
        let manifest = manifest();
        let current = "0123456789abcdef0123456789abcdef01234567";
        assert!(!update_available(&manifest, current, "0.14.1"));
        assert!(!update_available(&manifest, "0123456", "0.14.1"));
        assert!(update_available(&manifest, "fedcba9876543210fedcba9876543210fedcba98", "0.14.1"));

        let mut older = manifest;
        older.commit.clear();
        older.version = "0.14.1".to_owned();
        assert!(!update_available(&older, "", "0.14.1"));
        older.version = "0.15.0".to_owned();
        assert!(update_available(&older, "", "0.14.1"));
    }

    #[test]
    fn manifest_is_fetched_over_http_from_the_override_url() {
        let text = serde_json::to_string(&manifest()).expect("serialize");
        let (url, server) = serve_once(text.into_bytes(), "application/json");
        let fetched = fetch_manifest_from(&url).expect("fetch manifest");
        assert_eq!(fetched, manifest());
        server.join().expect("server thread");
    }

    #[test]
    fn download_checks_sha_and_writes_bytes() {
        let dir = temp_dir("download");
        let body = b"new binary bytes".to_vec();
        let expected = hex(&Sha256::digest(&body));
        let (url, server) = serve_once(body.clone(), "application/octet-stream");

        let dest = dir.join("new-binary");
        download_verified(&url, &dest, &expected).expect("verified download");
        assert_eq!(fs::read(&dest).expect("read"), body);
        server.join().expect("server thread");

        // Wrong hash: fails and removes what it wrote.
        let (url, server) = serve_once(b"tampered".to_vec(), "application/octet-stream");
        let bad = dir.join("bad-binary");
        let err = download_verified(&url, &bad, &expected).expect_err("must refuse");
        assert!(err.contains("sha256"), "{err}");
        assert!(!bad.exists());
        server.join().expect("server thread");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replacing_the_binary_is_atomic_and_executable() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_dir("replace");
        let target = dir.join("nerea-desktop");
        let temp = dir.join(".nerea-desktop.new");
        fs::write(&target, b"old").expect("write old");
        fs::write(&temp, b"new").expect("write new");

        replace_binary(&temp, &target).expect("replace");
        assert_eq!(fs::read(&target).expect("read new"), b"new");
        assert!(!temp.exists());
        let mode = fs::metadata(&target).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_default_manifest_is_the_rolling_release() {
        assert!(DEFAULT_MANIFEST_URL.starts_with("https://"));
        assert!(DEFAULT_MANIFEST_URL.ends_with("/releases/download/rolling/latest.json"));
    }
}
