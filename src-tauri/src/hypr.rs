//! Talking to the compositor, cheaply.
//!
//! Two things push against each other here. Wayland forbids a client from
//! placing its own window, so moving her is the compositor's job. But the
//! native way to ask for that — a drag region, or `start_dragging` — only works
//! while the button press is being handled, and it then grabs the pointer, so
//! every later press goes to the compositor and a plain click can never be
//! detected. Dragging her and clicking her cannot both ride on that path.
//!
//! So the movement is driven from here instead: while the pointer travels, the
//! window is placed where it should be. Same dispatcher the docking code
//! already uses, only through the command socket instead of one `hyprctl`
//! process per mouse move.
//!
//! Everything is optional: a compositor without these sockets reports
//! [`available`] as false, and the UI keeps the native drag region instead.

use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::Mutex,
    time::Duration,
};

/// Where a drag started: the window's corner and the pointer that grabbed it.
#[derive(Debug, Clone)]
struct Grab {
    address: String,
    origin: (i32, i32),
    cursor: (f64, f64),
}

static GRAB: Mutex<Option<Grab>> = Mutex::new(None);

fn socket_dir() -> Option<PathBuf> {
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .unwrap_or_else(|| PathBuf::from("/tmp"));

    let dir = runtime.join("hypr").join(signature);
    dir.exists().then_some(dir)
}

fn socket_path() -> Option<PathBuf> {
    let path = socket_dir()?.join(".socket.sock");
    path.exists().then_some(path)
}

/// The event socket: the compositor streams workspace, monitor and window
/// changes here. Followers reconnect if Hyprland restarts.
pub fn event_socket() -> Option<PathBuf> {
    let path = socket_dir()?.join(".socket2.sock");
    path.exists().then_some(path)
}

/// Runs `handler` for every event line, forever, reconnecting on failure.
/// Does nothing off Hyprland.
pub fn watch_events<F: FnMut(&str) + Send + 'static>(mut handler: F) {
    if event_socket().is_none() {
        return;
    }

    std::thread::spawn(move || {
        loop {
            if let Some(socket) = event_socket()
                && let Ok(stream) = UnixStream::connect(socket)
            {
                let reader = BufReader::new(stream);
                for line in reader.lines().map_while(Result::ok) {
                    handler(line.trim());
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Events after which she should check whether the person moved to another
/// workspace or monitor.
pub fn is_follow_event(line: &str) -> bool {
    let Some((event, _)) = line.split_once(">>") else {
        return false;
    };
    matches!(
        event,
        "workspace"
            | "workspacev2"
            | "focusedmon"
            | "focusedmonv2"
            | "monitoradded"
            | "monitoraddedv2"
            | "monitorremoved"
            | "monitorremovedv2"
            | "configreloaded"
    )
}

/// One request on the command socket: no process, no polling.
fn command(request: &str) -> Option<String> {
    let path = socket_path()?;
    let mut stream = UnixStream::connect(path).ok()?;
    stream.set_read_timeout(Some(Duration::from_millis(500))).ok()?;
    stream.write_all(request.as_bytes()).ok()?;
    stream.shutdown(std::net::Shutdown::Write).ok()?;

    let mut reply = String::new();
    stream.read_to_string(&mut reply).ok()?;
    Some(reply)
}

/// Whether this compositor can be driven. False on anything but Hyprland.
pub fn available() -> bool {
    socket_path().is_some()
}

/// The pointer's position on the layout, straight from the compositor.
fn cursor() -> Option<(f64, f64)> {
    let reply = command("cursorpos")?;
    let (x, y) = reply.trim().split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// A window address as Hyprland prints it: `0x` and a run of hex digits.
fn parse_address(text: &str) -> Option<String> {
    let text = text.trim();
    let hex = text.strip_prefix("0x")?;
    if hex.is_empty() || hex.len() > 16 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(text.to_owned())
}

fn move_to(address: &str, x: i32, y: i32) -> bool {
    let request = format!(
        "dispatch hl.dsp.window.move({{ x = {x}, y = {y}, window = \"address:{address}\" }})"
    );
    command(&request).is_some()
}

fn dispatch(expression: &str) -> bool {
    let Some(reply) = command(&format!("dispatch {expression}")) else {
        return false;
    };
    let reply = reply.trim().to_ascii_lowercase();
    !(reply.contains("error")
        || reply.contains("invalid")
        || reply.contains("not found")
        || reply.contains("expected"))
}

fn move_to_workspace_expression(address: &str, workspace: i64) -> String {
    format!(
        "hl.dsp.window.move({{ workspace = {workspace}, window = \"address:{address}\", follow = false, silent = true }})"
    )
}

/// Moves one window to a workspace without following it or stealing focus.
/// Used by the follower so she travels with her person silently.
pub fn move_window_to_workspace(address: &str, workspace: i64) -> bool {
    let Some(address) = parse_address(address) else {
        return false;
    };
    if workspace <= 0 {
        return false;
    }
    dispatch(&move_to_workspace_expression(&address, workspace))
}

/// Keeps her out of the tiling layout. A fixed-size window floats on its own;
/// a resizable one has to be asked.
pub fn float(address: &str) -> bool {
    let Some(address) = parse_address(address) else {
        return false;
    };
    let request =
        format!("dispatch hl.dsp.window.float({{ action = \"enable\", window = \"address:{address}\" }})");
    command(&request).is_some()
}

/// Remembers where the window and the pointer are when a drag starts.
pub fn begin(address: &str, origin: (i32, i32)) -> Result<(), String> {
    let address = parse_address(address).ok_or("unreadable window address")?;
    let cursor = cursor().ok_or("could not read the pointer")?;

    let mut guard = GRAB.lock().map_err(|_| "drag state poisoned".to_owned())?;
    *guard = Some(Grab { address, origin, cursor });
    Ok(())
}

/// Places the window where the pointer has taken it. Cheap enough to run often.
pub fn step() -> Result<(), String> {
    let grab = {
        let guard = GRAB.lock().map_err(|_| "drag state poisoned".to_owned())?;
        guard.clone().ok_or("no drag in progress")?
    };

    let cursor = cursor().ok_or("could not read the pointer")?;
    let dx = (cursor.0 - grab.cursor.0).round() as i32;
    let dy = (cursor.1 - grab.cursor.1).round() as i32;
    if dx == 0 && dy == 0 {
        return Ok(());
    }

    if move_to(&grab.address, grab.origin.0 + dx, grab.origin.1 + dy) {
        Ok(())
    } else {
        Err("the compositor refused to move the window".to_owned())
    }
}

pub fn end() {
    if let Ok(mut guard) = GRAB.lock() {
        *guard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_address_is_hex_behind_a_prefix() {
        assert_eq!(parse_address("0x560875af3e40").as_deref(), Some("0x560875af3e40"));
        assert_eq!(parse_address("  0xdeadbeef  ").as_deref(), Some("0xdeadbeef"));
    }

    #[test]
    fn nonsense_addresses_are_refused() {
        assert!(parse_address("0x123").is_some(), "short but valid hex");
        assert!(parse_address("0x").is_none());
        assert!(parse_address("nope").is_none());
        assert!(parse_address("").is_none());
        assert!(parse_address("0xzz").is_none());
    }

    #[test]
    fn stepping_without_a_grab_is_an_error_not_a_panic() {
        end();
        assert!(step().is_err());
    }

    #[test]
    fn beginning_a_drag_needs_a_real_window() {
        assert!(begin("nope", (0, 0)).is_err());
    }

    #[test]
    fn moving_her_between_workspaces_never_follows_or_focuses() {
        let expression = move_to_workspace_expression("0xdeadbeef", 4);
        assert_eq!(
            expression,
            "hl.dsp.window.move({ workspace = 4, window = \"address:0xdeadbeef\", follow = false, silent = true })"
        );
        assert!(!move_window_to_workspace("not-an-address", 4));
        assert!(!move_window_to_workspace("0xdeadbeef", 0));
    }

    #[test]
    fn only_workspace_and_monitor_events_trigger_the_follow() {
        assert!(is_follow_event("workspace>>3"));
        assert!(is_follow_event("workspacev2>>3,3"));
        assert!(is_follow_event("focusedmon>>DP-1,2"));
        assert!(is_follow_event("focusedmonv2>>DP-1,2"));
        assert!(is_follow_event("monitoradded>>DP-2"));
        assert!(is_follow_event("monitorremoved>>DP-2"));
        assert!(!is_follow_event("activewindow>>kitty,shell"));
        assert!(!is_follow_event("openwindow>>0x123,2,kitty,title"));
        assert!(!is_follow_event("no separator"));
    }
}
