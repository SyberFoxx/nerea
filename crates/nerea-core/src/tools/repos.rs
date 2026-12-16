//! Every repository on the machine, through mihari, in compact text.
//!
//! `mihari --json --full` is ~160 KB for 39 repositories: enough to eat a whole
//! context window. This tool reads it and prints one line per repository, or
//! one repository's details when asked by name.

use std::process::Command;

use serde::Deserialize;

const MAX_CHARS: usize = 7_500;
const SUBJECT_CHARS: usize = 70;

/// Runs `mihari --json --full` and formats the answer. `repo` selects one.
pub fn list(repo: Option<&str>) -> Result<String, String> {
    let program = std::env::var("NEREA_MIHARI").unwrap_or_else(|_| "mihari".to_owned());
    let output = Command::new(&program)
        .args(["--json", "--full"])
        .output()
        .map_err(|err| format!("no pude ejecutar «{program}»: {err}"))?;

    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        let why = why.trim();
        return Err(if why.is_empty() {
            format!("«{program}» terminó con {:?}", output.status.code())
        } else {
            format!("«{program}» falló: {}", cut(why, 200))
        });
    }

    summarize(&String::from_utf8_lossy(&output.stdout), repo)
}

/// Formats the JSON mihari prints. Pure, so the shape is tested without running it.
pub fn summarize(json: &str, query: Option<&str>) -> Result<String, String> {
    let repos: Vec<Repo> =
        serde_json::from_str(json).map_err(|err| format!("mihari devolvió JSON ilegible: {err}"))?;

    if repos.is_empty() {
        return Ok("mihari no encontró repositorios.".to_owned());
    }

    let query = query.map(str::trim).filter(|value| !value.is_empty());
    if let Some(asked) = query {
        if let Some(exact) = repos.iter().find(|repo| repo.name.eq_ignore_ascii_case(asked)) {
            return Ok(detail(exact));
        }

        let needle = asked.to_lowercase();
        let matches: Vec<&Repo> =
            repos.iter().filter(|repo| repo.name.to_lowercase().contains(&needle)).collect();
        return match matches.len() {
            0 => Err(format!(
                "no encontré un repositorio que coincida con «{asked}». Los que hay: {}",
                names(&repos)
            )),
            1 => Ok(detail(matches[0])),
            _ => Ok(format!(
                "Hay {} repositorios que coinciden con «{}»: {}. Decime cuál.",
                matches.len(),
                asked,
                matches.iter().map(|repo| repo.name.as_str()).take(10).collect::<Vec<_>>().join(", ")
            )),
        };
    }

    let mut out = format!("{} repositorios (mihari):\n", repos.len());
    for repo in &repos {
        out.push_str(&summary_line(repo));
        out.push('\n');
    }
    Ok(cap(out))
}

fn summary_line(repo: &Repo) -> String {
    if !repo.err.trim().is_empty() {
        return format!("- {} | ERROR: {}", repo.name, cut(repo.err.trim(), 120));
    }

    let mut parts = vec![
        format!("rama {}", branch_label(repo)),
        sync_text(repo),
    ];
    if !repo.tag.is_empty() {
        let ahead = if repo.tag_ahead > 0 { format!(" (+{})", repo.tag_ahead) } else { String::new() };
        parts.push(format!("tag {}{ahead}", repo.tag));
    }
    parts.push(dirty_text(repo));
    parts.push(last_text(repo));
    format!("- {} | {}", repo.name, parts.join(" | "))
}

fn detail(repo: &Repo) -> String {
    let mut out = format!("{}\n", repo.name);
    let path = if repo.path.is_empty() { "(remota, sin checkout local)" } else { repo.path.as_str() };
    out.push_str(&format!("- ruta: {path}\n"));
    if !repo.group.trim().is_empty() {
        out.push_str(&format!("- grupo: {}\n", repo.group));
    }
    out.push_str(&format!("- rama: {}", branch_label(repo)));
    if let Some(upstream) = &repo.upstream
        && !upstream.is_empty()
    {
        out.push_str(&format!(" · upstream {upstream}"));
    }
    out.push_str(&format!(" · {}\n", sync_text(repo)));
    if !repo.tag.is_empty() {
        out.push_str(&format!("- tag: {}\n", repo.tag));
    }
    out.push_str(&format!("- cambios: {}\n", dirty_text(repo)));
    if !repo.err.trim().is_empty() {
        out.push_str(&format!("- error de mihari: {}\n", cut(repo.err.trim(), 200)));
    }

    let last_parts = match &repo.last {
        Some(last) if !repo.no_commits => commit_parts(last),
        _ => Vec::new(),
    };
    if last_parts.is_empty() {
        out.push_str("- último commit: ninguno\n");
    } else {
        out.push_str(&format!("- último commit: {}\n", last_parts.join(" · ")));
    }

    if let Some(recent) = &repo.recent
        && !recent.is_empty()
    {
        out.push_str("- recientes:\n");
        for commit in recent.iter().take(5) {
            let parts = commit_parts(commit);
            if parts.is_empty() {
                continue;
            }
            out.push_str(&format!("  - {}\n", parts.join(" · ")));
        }
    }

    if let Some(branches) = &repo.branches
        && !branches.is_empty()
    {
        out.push_str("- ramas:\n");
        for branch in branches.iter().take(12) {
            let current = if branch.current { " (actual)" } else { "" };
            let upstream = match &branch.upstream {
                Some(value) if !value.is_empty() => format!(" -> {value}"),
                _ => String::new(),
            };
            let when = date(&branch.when).map(|date| format!(" · {date}")).unwrap_or_default();
            out.push_str(&format!(
                "  - {}{current}{upstream}{when} · {}\n",
                branch.name,
                cut(&one_line(&branch.subject), SUBJECT_CHARS)
            ));
        }
    }

    if let Some(stashes) = &repo.stashes
        && !stashes.is_empty()
    {
        out.push_str("- stashes:\n");
        for stash in stashes.iter().take(8) {
            out.push_str(&format!(
                "  - {} · {} · {}\n",
                stash.reference,
                stash.when,
                cut(&one_line(&stash.subject), SUBJECT_CHARS)
            ));
        }
    }

    cap(out)
}

fn names(repos: &[Repo]) -> String {
    repos.iter().map(|repo| repo.name.as_str()).take(50).collect::<Vec<_>>().join(", ")
}

fn branch_label(repo: &Repo) -> String {
    if repo.detached {
        "HEAD separado".to_owned()
    } else if !repo.branch.is_empty() {
        repo.branch.clone()
    } else if repo.path.is_empty() {
        "remoto".to_owned()
    } else {
        "sin rama".to_owned()
    }
}

fn commit_parts(commit: &Commit) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(hash) = short_hash(&commit.hash) {
        parts.push(hash);
    }
    if let Some(date) = date(&commit.when) {
        parts.push(date);
    }
    let subject = cut(&one_line(&commit.subject), SUBJECT_CHARS);
    if !subject.is_empty() {
        parts.push(subject);
    }
    parts
}

/// The compact line keeps the baseline format: date and subject, no hash.
fn last_text(repo: &Repo) -> String {
    if repo.no_commits {
        return "sin commits".to_owned();
    }
    let Some(last) = &repo.last else {
        return "sin commits".to_owned();
    };
    let mut parts = Vec::new();
    if let Some(date) = date(&last.when) {
        parts.push(date);
    }
    let subject = cut(&one_line(&last.subject), SUBJECT_CHARS);
    if !subject.is_empty() {
        parts.push(subject);
    }
    if parts.is_empty() { "sin commits".to_owned() } else { format!("último: {}", parts.join(" · ")) }
}

fn sync_text(repo: &Repo) -> String {
    let has_upstream = repo.upstream.as_deref().is_some_and(|value| !value.is_empty());
    if repo.ahead == 0 && repo.behind == 0 {
        return if has_upstream { "sync ok".to_owned() } else { "sin upstream".to_owned() };
    }
    format!("sync +{}/-{}", repo.ahead, repo.behind)
}

fn dirty_text(repo: &Repo) -> String {
    if repo.dirty <= 0 {
        return "limpio".to_owned();
    }
    let mut parts: Vec<String> = Vec::new();
    let kinds = [
        (repo.added, "añadidos"),
        (repo.modified, "modificados"),
        (repo.deleted, "borrados"),
        (repo.renamed, "renombrados"),
        (repo.untracked, "sin trackear"),
        (repo.conflicts, "conflictos"),
    ];
    for (count, label) in kinds {
        if count > 0 {
            parts.push(format!("{count} {label}"));
        }
    }
    if parts.is_empty() {
        format!("{} cambios", repo.dirty)
    } else {
        format!("{} cambios ({})", repo.dirty, parts.join(", "))
    }
}

fn date(when: &str) -> Option<String> {
    if when.is_empty() || when.starts_with("0001-") {
        return None;
    }
    Some(when.chars().take(10).collect())
}

fn short_hash(hash: &str) -> Option<String> {
    let short: String = hash.chars().take(7).collect();
    (!short.is_empty()).then_some(short)
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}…")
}

fn cap(text: String) -> String {
    if text.chars().count() <= MAX_CHARS {
        return text;
    }
    let kept: String = text.chars().take(MAX_CHARS).collect();
    format!("{kept}\n\n[recortado: la lista era más larga]")
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Repo {
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    group: String,
    #[serde(default)]
    branch: String,
    #[serde(default)]
    detached: bool,
    #[serde(default)]
    upstream: Option<String>,
    #[serde(default)]
    ahead: i64,
    #[serde(default)]
    behind: i64,
    #[serde(default)]
    dirty: i64,
    #[serde(default)]
    added: i64,
    #[serde(default)]
    modified: i64,
    #[serde(default)]
    deleted: i64,
    #[serde(default)]
    renamed: i64,
    #[serde(default)]
    untracked: i64,
    #[serde(default)]
    conflicts: i64,
    #[serde(default)]
    tag: String,
    #[serde(default)]
    tag_ahead: i64,
    #[serde(default)]
    last: Option<Commit>,
    #[serde(default)]
    recent: Option<Vec<Commit>>,
    #[serde(default)]
    branches: Option<Vec<Branch>>,
    #[serde(default)]
    stashes: Option<Vec<Stash>>,
    #[serde(default)]
    err: String,
    #[serde(default)]
    no_commits: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Commit {
    #[serde(default)]
    hash: String,
    #[serde(default)]
    subject: String,
    #[serde(default)]
    when: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Branch {
    #[serde(default)]
    name: String,
    #[serde(default)]
    upstream: Option<String>,
    #[serde(default)]
    subject: String,
    #[serde(default)]
    when: String,
    #[serde(default)]
    current: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Stash {
    #[serde(rename = "Ref", default)]
    reference: String,
    #[serde(default)]
    when: String,
    #[serde(default)]
    subject: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[
      {"Name":"nerea","Path":"/home/ramses/Proyectos/nerea","Group":"Proyectos","Branch":"main",
       "Upstream":"origin/main","Ahead":2,"Behind":1,"Dirty":3,"Added":1,"Modified":1,"Untracked":1,
       "Deleted":0,"Renamed":0,"Conflicts":0,"Tag":"v0.14.1","TagAhead":1,
       "Last":{"Hash":"abcdef1234567","Author":"Lioner","Subject":"feat: clipboard tool, trusted mihari and tool-first prompt","When":"2026-12-16T10:00:00-04:00"},
       "Recent":[{"Hash":"abcdef1234567","Subject":"feat: clipboard tool, trusted mihari and tool-first prompt","When":"2026-12-16T10:00:00-04:00"},{"Hash":"1234567890abc","Subject":"fix: previous","When":"2026-12-15T09:00:00-04:00"}],
       "Branches":[{"Name":"main","Upstream":"origin/main","Subject":"feat: clipboard","When":"2026-12-16T10:00:00-04:00","Current":true},{"Name":"feat/x","Upstream":"","Subject":"wip","When":"2026-12-14T09:00:00-04:00","Current":false}],
       "Stashes":[{"Ref":"stash@{0}","When":"2 weeks ago","Subject":"On main: wip"}],"Err":""},
      {"Name":"nerea_bot","Path":"/home/ramses/Proyectos/nerea_bot","Branch":"dev",
       "Upstream":null,"Ahead":0,"Behind":0,"Dirty":0,"Tag":"","Last":null,"Recent":null,
       "Branches":null,"Stashes":null,"Err":""}
    ]"#;

    #[test]
    fn the_summary_is_one_compact_line_per_repository() {
        let text = summarize(SAMPLE, None).expect("summary");

        assert!(text.starts_with("2 repositorios"), "{text}");
        let nerea = text.lines().find(|line| line.starts_with("- nerea |")).expect("nerea line");
        assert!(nerea.contains("rama main"), "{nerea}");
        assert!(nerea.contains("sync +2/-1"), "{nerea}");
        assert!(nerea.contains("tag v0.14.1 (+1)"), "{nerea}");
        assert!(nerea.contains("3 cambios"), "{nerea}");
        assert!(nerea.contains("1 añadidos"), "{nerea}");
        assert!(nerea.contains("1 sin trackear"), "{nerea}");
        assert!(nerea.contains("2026-12-16"), "{nerea}");
        assert!(nerea.contains("feat: clipboard tool"), "{nerea}");

        let bot = text.lines().find(|line| line.starts_with("- nerea_bot |")).expect("bot line");
        assert!(bot.contains("sin upstream"), "{bot}");
        assert!(bot.contains("limpio"), "{bot}");
        assert!(bot.contains("sin commits"), "{bot}");
        assert!(!text.contains('"'), "no JSON leaks into the summary: {text}");
    }

    #[test]
    fn asking_for_one_repository_returns_its_details() {
        let text = summarize(SAMPLE, Some("nerea")).expect("detail");

        assert!(text.starts_with("nerea\n"), "{text}");
        assert!(text.contains("- ruta: /home/ramses/Proyectos/nerea"), "{text}");
        assert!(text.contains("upstream origin/main"), "{text}");
        assert!(text.contains("sync +2/-1"), "{text}");
        assert!(text.contains("abcdef1"), "{text}");
        assert!(text.contains("feat/x"), "{text}");
        assert!(text.contains("stash@{0}"), "{text}");
        assert!(text.contains("2 weeks ago"), "{text}");
    }

    #[test]
    fn an_exact_name_wins_over_a_longer_one() {
        let text = summarize(SAMPLE, Some("nerea_bot")).expect("exact");
        assert!(text.starts_with("nerea_bot\n"), "{text}");
        assert!(text.contains("/home/ramses/Proyectos/nerea_bot"), "{text}");
    }

    #[test]
    fn an_ambiguous_query_lists_the_candidates() {
        let text = summarize(SAMPLE, Some("nere")).expect("ambiguous");
        assert!(text.contains("coinciden"), "{text}");
        assert!(text.contains("nerea_bot"), "{text}");
    }

    #[test]
    fn an_unknown_query_lists_what_exists() {
        let err = summarize(SAMPLE, Some("no-existe")).expect_err("unknown");
        assert!(err.contains("no encontré"), "{err}");
        assert!(err.contains("nerea, nerea_bot"), "{err}");
    }

    #[test]
    fn the_compact_line_keeps_the_baseline_format_without_the_hash() {
        let text = summarize(SAMPLE, None).expect("summary");
        let line = text.lines().find(|line| line.starts_with("- nerea |")).expect("nerea line");
        assert!(
            line.ends_with("último: 2026-12-16 · feat: clipboard tool, trusted mihari and tool-first prompt"),
            "{line}"
        );
        assert!(!line.contains("abcdef1"), "the summary never carried the hash: {line}");
    }

    #[test]
    fn no_commits_and_remote_entries_do_not_print_garbage_dates() {
        let sample = r#"[
          {"Name":"vacio","Path":"/p/vacio","Branch":"main","NoCommits":true,
           "Last":{"Hash":"","Subject":"","When":"0001-01-01T00:00:00Z"},"Err":""},
          {"Name":"remoto","Path":"","Branch":"","FullName":"u/remoto",
           "Last":{"Hash":"","Subject":"mi repo","When":"2026-12-01T16:41:24Z"},"Err":""}
        ]"#;
        let text = summarize(sample, None).expect("summary");
        assert!(text.contains("sin commits"), "{text}");
        assert!(!text.contains("0001-01-01"), "{text}");
        assert!(!text.contains("???????"), "{text}");

        let vacio = summarize(sample, Some("vacio")).expect("detail");
        assert!(vacio.contains("último commit: ninguno"), "{vacio}");
        let remoto = summarize(sample, Some("remoto")).expect("remote detail");
        assert!(remoto.contains("(remota, sin checkout local)"), "{remoto}");
        assert!(remoto.contains("rama: remoto"), "{remoto}");
        assert!(remoto.contains("mi repo"), "{remoto}");
    }

    /// The real mihari, on this machine: proves the struct still matches its JSON.
    #[test]
    #[ignore = "needs mihari installed"]
    fn the_live_snapshot_is_compact_and_readable() {
        let all = list(None).expect("live list");
        eprintln!("mihari list: {} chars", all.chars().count());
        assert!(all.contains("repositorios (mihari)"), "{all}");
        assert!(all.chars().count() < MAX_CHARS + 100, "the list must stay compact");

        let nerea = list(Some("nerea")).expect("live detail");
        eprintln!("{}", nerea.lines().take(8).collect::<Vec<_>>().join("\n"));
        assert!(nerea.starts_with("nerea\n"), "{nerea}");
        assert!(nerea.contains("/home/ramses/Proyectos/nerea"), "{nerea}");
    }
}
