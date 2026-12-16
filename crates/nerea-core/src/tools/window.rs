//! Typed window and workspace control through Hyprland.
//!
//! The model never writes a dispatcher: it asks for one of four actions and
//! gives a window query or a workspace number. Addresses are validated hex and
//! the dispatch strings come from fixed templates, so `hyprctl dispatch exec`
//! cannot be reached from here. That is why `hyprctl` left the command allowlist.

use serde::Deserialize;
use serde_json::Value;

use super::cut;

const MAX_LISTED: usize = 60;
const SUBJECT_CHARS: usize = 60;

#[derive(Debug, Clone, Deserialize)]
struct RawClient {
    #[serde(default)]
    address: String,
    #[serde(default)]
    class: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    workspace: Value,
    #[serde(default)]
    mapped: bool,
    #[serde(default)]
    hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub address: String,
    pub class: String,
    pub title: String,
    pub workspace: String,
}

/// Runs one typed window action.
pub fn run(args: &Value) -> Result<String, String> {
    let action = args.get("action").and_then(Value::as_str).unwrap_or_default().trim();
    match action {
        "list" => list(),
        "focus" => focus(args),
        "workspace" => switch_workspace(args),
        "move" => move_window(args),
        other => Err(format!(
            "acción de ventana desconocida «{other}»: usá list, focus, workspace o move"
        )),
    }
}

fn list() -> Result<String, String> {
    let windows = clients()?;
    if windows.is_empty() {
        return Ok("No hay ventanas abiertas para mostrar.".to_owned());
    }
    let mut out = format!("{} ventanas abiertas:\n", windows.len());
    for window in windows.iter().take(MAX_LISTED) {
        out.push_str(&format!(
            "- {} | «{}» | escritorio {} | {}\n",
            window.class,
            cut(&window.title, SUBJECT_CHARS),
            window.workspace,
            window.address
        ));
    }
    if windows.len() > MAX_LISTED {
        out.push_str(&format!("[…y {} más]\n", windows.len() - MAX_LISTED));
    }
    Ok(out)
}

fn focus(args: &Value) -> Result<String, String> {
    let target = resolve_target(&clients()?, args)?;
    dispatch(&format!(
        "hl.dsp.focus({{ window = \"address:{}\" }})",
        target.address
    ))?;
    Ok(format!(
        "Enfoqué «{}» — «{}».",
        target.class,
        cut(&target.title, SUBJECT_CHARS)
    ))
}

fn switch_workspace(args: &Value) -> Result<String, String> {
    let requested = args
        .get("workspace")
        .and_then(Value::as_str)
        .ok_or_else(|| "falta «workspace»: un número del 1 al 99, next o prev".to_owned())?;
    let workspace = workspace_token(requested)?;
    dispatch(&format!("hl.dsp.focus({{ workspace = \"{workspace}\" }})"))?;
    Ok(format!("Cambié al escritorio {workspace}."))
}

fn move_window(args: &Value) -> Result<String, String> {
    let requested = args
        .get("workspace")
        .and_then(Value::as_str)
        .ok_or_else(|| "falta «workspace»: un número del 1 al 99, next o prev".to_owned())?;
    let workspace = workspace_token(requested)?;

    let has_query = args.get("app").and_then(Value::as_str).is_some_and(|value| !value.trim().is_empty())
        || args.get("address").and_then(Value::as_str).is_some_and(|value| !value.trim().is_empty());
    let expression = if has_query {
        let target = resolve_target(&clients()?, args)?;
        format!(
            "hl.dsp.window.move({{ workspace = \"{workspace}\", window = \"address:{}\" }})",
            target.address
        )
    } else {
        format!("hl.dsp.window.move({{ workspace = \"{workspace}\" }})")
    };
    dispatch(&expression)?;
    Ok(format!("Moví la ventana al escritorio {workspace}."))
}

fn dispatch(expression: &str) -> Result<(), String> {
    let output = std::process::Command::new("hyprctl")
        .args(["dispatch", expression])
        .output()
        .map_err(|err| format!("no pude hablar con Hyprland: {err}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reply = format!("{} {}", stdout.trim(), stderr.trim()).trim().to_lowercase();
    if !output.status.success()
        || reply.contains("error")
        || reply.contains("invalid")
        || reply.contains("not found")
        || reply.contains("expected")
    {
        return Err(format!("Hyprland rechazó la acción: {}", cut(reply.trim(), 160)));
    }
    Ok(())
}

fn clients() -> Result<Vec<Window>, String> {
    let output = std::process::Command::new("hyprctl")
        .args(["clients", "-j"])
        .output()
        .map_err(|err| format!("no pude leer las ventanas: {err}"))?;
    if !output.status.success() {
        return Err("Hyprland no respondió la lista de ventanas".to_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_clients(&text)
}

/// Parses `hyprctl clients -j`, keeping only visible windows that are not ours.
pub fn parse_clients(json: &str) -> Result<Vec<Window>, String> {
    let raw: Vec<RawClient> =
        serde_json::from_str(json).map_err(|err| format!("la lista de ventanas llegó ilegible: {err}"))?;
    let windows = raw
        .into_iter()
        .filter(|client| client.mapped && !client.hidden)
        .filter(|client| !is_own_window(client))
        .filter_map(|client| {
            let address = parse_address(&client.address)?;
            Some(Window {
                address,
                class: client.class,
                title: client.title,
                workspace: workspace_name(&client.workspace),
            })
        })
        .collect();
    Ok(windows)
}

fn is_own_window(client: &RawClient) -> bool {
    let class = client.class.to_lowercase();
    let title = client.title.to_lowercase();
    class.contains("nerea") || title.contains("nerea avatar")
}

fn workspace_name(value: &Value) -> String {
    if let Some(name) = value.get("name").and_then(Value::as_str)
        && !name.is_empty()
    {
        return name.to_owned();
    }
    if let Some(id) = value.get("id").and_then(Value::as_i64) {
        return id.to_string();
    }
    "?".to_owned()
}

/// A window address as Hyprland prints it: `0x` and 1 to 16 hex digits.
pub fn parse_address(text: &str) -> Option<String> {
    let text = text.trim();
    let hex = text.strip_prefix("0x")?;
    if hex.is_empty() || hex.len() > 16 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(text.to_owned())
}

/// A workspace the dispatcher accepts: 1–99, or `next`/`prev`.
pub fn workspace_token(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    match trimmed.to_lowercase().as_str() {
        "next" | "siguiente" => return Ok("r+1".to_owned()),
        "prev" | "previous" | "anterior" => return Ok("r-1".to_owned()),
        _ => {}
    }
    let number: u32 = trimmed
        .parse()
        .map_err(|_| "el escritorio tiene que ser un número del 1 al 99, next o prev".to_owned())?;
    if (1..=99).contains(&number) {
        Ok(number.to_string())
    } else {
        Err("el escritorio tiene que ser un número del 1 al 99, next o prev".to_owned())
    }
}

/// Picks one window from `app` (class or title substring) or `address`.
fn resolve_target(windows: &[Window], args: &Value) -> Result<Window, String> {
    let asked_address = args.get("address").and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
    let asked_app = args.get("app").and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());

    match (asked_address, asked_app) {
        (Some(_), Some(_)) => Err("dame «app» o «address», no los dos".to_owned()),
        (Some(raw), None) => {
            let address = parse_address(raw)
                .ok_or_else(|| "«address» no parece una dirección de ventana de Hyprland".to_owned())?;
            windows
                .iter()
                .find(|window| window.address.eq_ignore_ascii_case(&address))
                .cloned()
                .ok_or_else(|| format!("no encontré una ventana con la dirección {address}"))
        }
        (None, Some(query)) => pick(windows, query),
        (None, None) => Err("falta «app» (parte del nombre o clase) o «address»".to_owned()),
    }
}

fn pick(windows: &[Window], query: &str) -> Result<Window, String> {
    let needle = query.to_lowercase();
    let matches: Vec<&Window> = windows
        .iter()
        .filter(|window| {
            window.class.to_lowercase().contains(&needle)
                || window.title.to_lowercase().contains(&needle)
        })
        .collect();
    match matches.len() {
        0 => Err(format!(
            "no encontré una ventana que coincida con «{}». Las abiertas: {}",
            cut(query, 30),
            labels(windows)
        )),
        1 => Ok(matches[0].clone()),
        _ => Err(format!(
            "Hay {} ventanas que coinciden con «{}»: {}. Pasame la dirección para elegir.",
            matches.len(),
            cut(query, 30),
            matches
                .iter()
                .map(|window| format!("{} ({})", window.class, window.address))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn labels(windows: &[Window]) -> String {
    if windows.is_empty() {
        return "ninguna".to_owned();
    }
    windows.iter().take(12).map(|window| window.class.as_str()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENTS: &str = r#"[
      {"address":"0x55648814f400","class":"brave-browser","title":"YouTube - Brave","workspace":{"id":3,"name":"3"},"mapped":true,"hidden":false},
      {"address":"0x5564885239f0","class":"discord","title":"Discord","workspace":{"id":2,"name":"2"},"mapped":true,"hidden":false},
      {"address":"0x556488112930","class":"kitty","title":"nerea dev","workspace":{"id":1,"name":"1"},"mapped":true,"hidden":false},
      {"address":"0x556488aaaaaa","class":"hidden-app","title":"oculta","workspace":{"id":1,"name":"1"},"mapped":false,"hidden":false},
      {"address":"0x556488bbbbbb","class":"nerea-desktop","title":"nerea avatar","workspace":{"id":1,"name":"1"},"mapped":true,"hidden":false}
    ]"#;

    #[test]
    fn clients_keep_only_visible_foreign_windows() {
        let windows = parse_clients(CLIENTS).expect("parse");
        assert_eq!(windows.len(), 3, "{windows:?}");
        assert!(windows.iter().any(|window| window.class == "kitty"));
        assert!(!windows.iter().any(|window| window.class == "hidden-app"));
        assert!(!windows.iter().any(|window| window.class == "nerea-desktop"));
        assert_eq!(windows[0].workspace, "3");
    }

    #[test]
    fn workspace_tokens_are_numeric_or_relative_only() {
        assert_eq!(workspace_token("3").as_deref(), Ok("3"));
        assert_eq!(workspace_token(" next ").as_deref(), Ok("r+1"));
        assert_eq!(workspace_token("anterior").as_deref(), Ok("r-1"));
        for bad in ["0", "100", "3; exec rm", "../x", "special:magic", ""] {
            assert!(workspace_token(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_address_is_validated_before_it_enters_a_dispatcher() {
        assert_eq!(parse_address("0x55648814f400").as_deref(), Some("0x55648814f400"));
        for bad in ["0x", "0xzz", "nope", "0x1234567890abcdef1"] {
            assert!(parse_address(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn resolving_a_target_matches_class_or_title_and_reports_ambiguity() {
        let windows = parse_clients(CLIENTS).expect("parse");
        let kitty = resolve_target(&windows, &serde_json::json!({ "app": "KITTY" })).expect("kitty");
        assert_eq!(kitty.class, "kitty");

        let by_title = resolve_target(&windows, &serde_json::json!({ "app": "YouTube" })).expect("title");
        assert_eq!(by_title.class, "brave-browser");

        let by_addr = resolve_target(
            &windows,
            &serde_json::json!({ "address": "0x5564885239f0" }),
        )
        .expect("address");
        assert_eq!(by_addr.class, "discord");

        let ambiguous = resolve_target(&windows, &serde_json::json!({ "app": "e" }))
            .expect_err("brave, discord, kitty all contain e");
        assert!(ambiguous.contains("coinciden"), "{ambiguous}");

        let missing = resolve_target(&windows, &serde_json::json!({ "app": "firefox" }))
            .expect_err("missing");
        assert!(missing.contains("no encontré"), "{missing}");
        assert!(missing.contains("kitty"), "{missing}");

        assert!(resolve_target(&windows, &serde_json::json!({})).is_err());
        assert!(resolve_target(&windows, &serde_json::json!({ "address": "0xzz" })).is_err());
    }

    #[test]
    #[ignore = "needs a Hyprland session"]
    fn the_live_client_list_is_readable() {
        let text = run(&serde_json::json!({ "action": "list" })).expect("live list");
        eprintln!("{text}");
        assert!(!text.is_empty());
    }

    #[test]
    fn bad_actions_and_missing_workspaces_are_messages_not_panics() {
        let err = run(&serde_json::json!({ "action": "exec", "command": "rm -rf /" }))
            .expect_err("must refuse");
        assert!(err.contains("desconocida"), "{err}");

        let missing = run(&serde_json::json!({ "action": "workspace" })).expect_err("missing");
        assert!(missing.contains("falta «workspace»"), "{missing}");

        let bad_workspace =
            run(&serde_json::json!({ "action": "move", "workspace": "3; exec x" }))
                .expect_err("bad workspace");
        assert!(bad_workspace.contains("1 al 99"), "{bad_workspace}");
    }
}
