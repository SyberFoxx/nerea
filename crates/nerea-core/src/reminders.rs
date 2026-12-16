//! Reminders that survive the chat being closed.
//!
//! A reminder is a small record in `$NEREA_DATA_DIR/reminders.json`: when it
//! is due and what to say. The core owns parsing, persistence and the due
//! check; the shell owns the timer that delivers them.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Datelike, Duration, Local, NaiveDateTime, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const MAX_TEXT_CHARS: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    pub id: u64,
    pub at_ms: i64,
    pub text: String,
}

pub fn store_path() -> PathBuf {
    crate::paths::data_dir().join("reminders.json")
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

/// Every stored reminder, sorted by when it fires. A broken file reads as empty
/// here; mutating paths use `load_checked` so a corrupt store is never overwritten.
pub fn load(path: &Path) -> Vec<Reminder> {
    load_checked(path).unwrap_or_default()
}

/// Reads the store without hiding a damaged file: mutating callers need the error.
pub fn load_checked(path: &Path) -> Result<Vec<Reminder>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(format!("no pude leer los recordatorios: {err}")),
    };
    let mut reminders: Vec<Reminder> =
        serde_json::from_str(&text).map_err(|err| format!("los recordatorios están dañados: {err}"))?;
    reminders.sort_by_key(|reminder| reminder.at_ms);
    Ok(reminders)
}

fn save(path: &Path, reminders: &[Reminder]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("no pude crear la carpeta: {err}"))?;
    }
    let text = serde_json::to_string_pretty(reminders).map_err(|err| err.to_string())?;
    let staging = path.with_extension("json.tmp");
    std::fs::write(&staging, text).map_err(|err| format!("no pude guardar los recordatorios: {err}"))?;
    std::fs::rename(&staging, path).map_err(|err| format!("no pude guardar los recordatorios: {err}"))
}

/// Stores one reminder. `at_ms` must be in the future relative to `now_ms`.
pub fn schedule_in(path: &Path, text: &str, at_ms: i64, now_ms: i64) -> Result<Reminder, String> {
    let text: String = text.trim().chars().take(MAX_TEXT_CHARS).collect();
    if text.is_empty() {
        return Err("falta el texto del recordatorio".to_owned());
    }
    if at_ms <= now_ms {
        return Err("esa hora ya pasó: pedime un momento futuro".to_owned());
    }

    let mut reminders = load_checked(path)?;
    let id = reminders.iter().map(|reminder| reminder.id).max().unwrap_or(0) + 1;
    let reminder = Reminder { id, at_ms, text };
    reminders.push(reminder.clone());
    save(path, &reminders)?;
    Ok(reminder)
}

/// Removes and returns every reminder due at `now_ms`.
pub fn take_due(path: &Path, now_ms: i64) -> Result<Vec<Reminder>, String> {
    let reminders = load_checked(path)?;
    let (due, rest): (Vec<Reminder>, Vec<Reminder>) =
        reminders.into_iter().partition(|reminder| reminder.at_ms <= now_ms);
    if due.is_empty() {
        return Ok(due);
    }
    save(path, &rest)?;
    Ok(due)
}

/// Parses what the model wrote as a time: RFC3339, a local date-time, or just
/// `HH:MM` (today, or tomorrow when that hour already passed).
pub fn parse_when(input: &str, now: DateTime<Local>) -> Result<DateTime<Local>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("falta la hora del recordatorio".to_owned());
    }

    if let Ok(parsed) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(parsed.with_timezone(&Local));
    }

    let formats = ["%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S"];
    if let Some(naive) = formats.iter().find_map(|format| {
        NaiveDateTime::parse_from_str(trimmed, format).ok()
    }) {
        return Local
            .from_local_datetime(&naive)
            .earliest()
            .ok_or_else(|| "esa hora no existe en tu zona horaria".to_owned());
    }

    let time = chrono::NaiveTime::parse_from_str(trimmed, "%H:%M")
        .map_err(|_| "no entendí la hora: usá 18:00 o 2026-12-16T18:00".to_owned())?;
    let today = now.date_naive();
    let candidate = NaiveDateTime::new(today, time);
    match Local.from_local_datetime(&candidate).earliest() {
        Some(parsed) if parsed > now => Ok(parsed),
        _ => {
            let tomorrow =
                today.succ_opt().ok_or_else(|| "esa fecha está fuera de rango".to_owned())?;
            Local
                .from_local_datetime(&NaiveDateTime::new(tomorrow, time))
                .earliest()
                .ok_or_else(|| "esa hora no existe en tu zona horaria".to_owned())
        }
    }
}

/// `remind` tool body, with the store path and clock explicit so tests can use
/// a scratch file and a fixed time.
pub fn run_tool(args: &Value, path: &Path, now: DateTime<Local>) -> Result<String, String> {
    let what = args
        .get("what")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "falta «what»".to_owned())?;
    let at_arg = args.get("at").and_then(Value::as_str).filter(|value| !value.trim().is_empty());
    let minutes = args.get("in_minutes").and_then(Value::as_u64);

    let target = match (at_arg, minutes) {
        (Some(_), Some(_)) => {
            return Err("dame «at» o «in_minutes», no los dos".to_owned());
        }
        (None, None) => {
            return Err("falta «at» (por ejemplo 18:00 o 2026-12-16T18:00) o «in_minutes»"
                .to_owned());
        }
        (Some(at), None) => parse_when(at, now)?,
        (None, Some(minutes)) => {
            if minutes == 0 {
                return Err("«in_minutes» tiene que ser mayor que cero".to_owned());
            }
            if minutes > 60 * 24 * 366 {
                return Err("«in_minutes» es demasiado grande".to_owned());
            }
            now + Duration::minutes(minutes as i64)
        }
    };

    let reminder = schedule_in(path, what, target.timestamp_millis(), now.timestamp_millis())?;
    let when = target.format("%Y-%m-%d a las %H:%M");
    Ok(format!(
        "Recordatorio programado para el {when}: «{}». Aviso aunque el chat esté cerrado.",
        reminder.text
    ))
}

/// The local clock line that travels in the prompt, so she can turn «a las 6»
/// into a real date instead of guessing.
pub fn clock_line_now() -> String {
    clock_line(Local::now().naive_local())
}

pub fn clock_line(now: NaiveDateTime) -> String {
    const DAYS: [&str; 7] =
        ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
    const MONTHS: [&str; 12] = [
        "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto",
        "septiembre", "octubre", "noviembre", "diciembre",
    ];
    let day = DAYS[now.weekday().num_days_from_monday() as usize];
    let month = MONTHS[now.month0() as usize];
    format!(
        "Hoy es {day} {} de {month} de {} y son las {:02}:{:02} (hora local).",
        now.day(),
        now.year(),
        now.hour(),
        now.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nerea-reminders-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir.join("reminders.json")
    }

    fn local(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .single()
            .expect("valid local time")
    }

    #[test]
    fn schedule_persists_and_take_due_removes_only_the_due_one() {
        let path = scratch("store");
        let now = 1_000_000i64;
        let first = schedule_in(&path, "turno", now + 60_000, now).expect("first");
        let second = schedule_in(&path, "llamar", now + 120_000, now).expect("second");
        assert_ne!(first.id, second.id);

        let stored = load(&path);
        assert_eq!(stored.len(), 2);
        assert_eq!(stored[0].text, "turno");

        let due = take_due(&path, now + 60_000).expect("due");
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].text, "turno");
        assert_eq!(load(&path).len(), 1);

        let rest = take_due(&path, now + 120_000).expect("rest due");
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].text, "llamar");
        assert!(load(&path).is_empty());
    }

    #[test]
    fn a_corrupt_store_is_an_error_and_is_not_overwritten() {
        let path = scratch("corrupt");
        std::fs::write(&path, "esto no es JSON").expect("fixture");
        let before = std::fs::read(&path).expect("read fixture");

        assert!(schedule_in(&path, "x", 2_000_000, 1_000_000).is_err());
        assert!(take_due(&path, 2_000_000).is_err());
        assert_eq!(std::fs::read(&path).expect("still there"), before);
    }

    #[test]
    fn a_past_or_empty_reminder_is_refused() {
        let path = scratch("refuse");
        let now = 1_000_000i64;
        assert!(schedule_in(&path, "x", now, now).is_err());
        assert!(schedule_in(&path, "   ", now + 1_000, now).is_err());
        assert!(load(&path).is_empty());
    }

    #[test]
    fn parsing_accepts_iso_local_and_hh_mm() {
        let now = local(2026, 12, 16, 14, 0);

        let full = parse_when("2026-12-16T18:00", now).expect("full");
        assert_eq!(full.hour(), 18);
        assert_eq!(full.day(), 16);

        let with_space = parse_when("2026-12-16 18:30", now).expect("space");
        assert_eq!(with_space.minute(), 30);

        let later = parse_when("18:00", now).expect("later today");
        assert_eq!(later.day(), 16);
        assert_eq!(later.hour(), 18);

        let passed = parse_when("09:00", now).expect("tomorrow");
        assert_eq!(passed.day(), 17);
        assert_eq!(passed.hour(), 9);

        assert!(parse_when("mañana", now).is_err());
        assert!(parse_when("", now).is_err());
    }

    #[test]
    fn the_tool_formats_the_confirmation_and_validates_arguments() {
        let path = scratch("tool");
        let now = local(2026, 12, 16, 14, 0);

        let ok = run_tool(
            &serde_json::json!({ "what": "el turno", "at": "18:00" }),
            &path,
            now,
        )
        .expect("scheduled");
        assert!(ok.contains("18:00"), "{ok}");
        assert!(ok.contains("el turno"), "{ok}");
        assert_eq!(load(&path).len(), 1);

        let relative = run_tool(
            &serde_json::json!({ "what": "sacar la ropa", "in_minutes": 30 }),
            &path,
            now,
        )
        .expect("relative");
        assert!(relative.contains("14:30"), "{relative}");

        for (args, needle) in [
            (serde_json::json!({ "at": "18:00" }), "falta «what»"),
            (serde_json::json!({ "what": "x" }), "falta «at»"),
            (
                serde_json::json!({ "what": "x", "at": "18:00", "in_minutes": 5 }),
                "no los dos",
            ),
            (serde_json::json!({ "what": "x", "in_minutes": 0 }), "mayor que cero"),
        ] {
            let err = run_tool(&args, &path, now).expect_err("must refuse");
            assert!(err.contains(needle), "{}", err);
        }
    }

    #[test]
    fn the_clock_line_is_local_and_readable() {
        let now = NaiveDateTime::parse_from_str("2026-12-16 14:05", "%Y-%m-%d %H:%M")
            .expect("naive");
        let line = clock_line(now);
        assert!(line.contains("miércoles"), "{line}");
        assert!(line.contains("16 de diciembre de 2026"), "{line}");
        assert!(line.contains("14:05"), "{line}");
    }
}
