use std::sync::Mutex;

use rusqlite::Connection;
use tauri::State;

use crate::commands::csv::parse_csv_line;

/// Parse the date forms and common ones csv's might use
/// The app stores in rfc3339
pub(crate) fn parse_when(raw: &str) -> Option<i64> {
	use chrono::{DateTime, NaiveDate, NaiveDateTime};

	if let Ok(stamped) = DateTime::parse_from_rfc3339(raw) {
		return Some(stamped.timestamp_millis());
	}

	for fmt in [
		"%Y-%m-%dT%H:%M:%S",
		"%Y-%m-%dT%H:%M",
		"%Y-%m-%d %H:%M:%S",
		"%Y-%m-%d %H:%M",
	] {
		if let Ok(naive) = NaiveDateTime::parse_from_str(raw, fmt) {
			return Some(naive.and_utc().timestamp_millis());
		}
	}

	NaiveDate::parse_from_str(raw, "%Y-%m-%d")
		.ok()
		.and_then(|date| date.and_hms_opt(0, 0, 0))
		.map(|midnight| midnight.and_utc().timestamp_millis())
}

/// parse HH:MM:SS into milliseconds
/// Re-implementation of parseDurationHMS from src/lib/utils/util.ts
/// A malformed value returns 0
fn parse_duration_hms(raw: &str) -> i64 {
	if raw.is_empty() {
		return 0;
	}

	let parts: Vec<&str> = raw.split(':').collect();
	if parts.len() != 3 {
		return 0;
	}

	let mut values = [0i64; 3];
	for (i, part) in parts.iter().enumerate() {
		match part.trim().parse::<i64>() {
			Ok(value) if value >= 0 => values[i] = value,
			// a negative or unparseable value makes the duration 0
			_ => return 0,
		}
	}

	(values[0] * 3600 + values[1] * 60 + values[2]) * 1000
}

/// csv row to insert time entry
struct EntryRow {
	task: String,
	category: String,
	start_date: String,
	end_date: Option<String>,
	duration_ms: i64,
}

/// parse the csv text and write every valid row
/// Modes: replace or append
#[tauri::command]
pub fn import_time_entries_csv(
	db: State<'_, Mutex<Connection>>,
	text: String,
	mode: String,
) -> Result<usize, String> {
	if mode != "append" && mode != "replace" {
		return Err("Invalid mode".to_string());
	}

	let conn = db.lock().map_err(|e| e.to_string())?;

	let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
	let lines: Vec<&str> = normalized.split('\n').collect();

	let header: Vec<String> = parse_csv_line(lines.first().copied().unwrap_or(""))
		.iter()
		.map(|h| h.trim().to_lowercase())
		.collect();

	let required = ["task", "category", "start", "end", "duration (hh:mm:ss)"];
	for col in required {
		if !header.iter().any(|h| h == col) {
			return Err(format!("Missing required column: {col}"));
		}
	}

	let csv_task = header.iter().position(|h| h == "task").unwrap_or(0);
	let csv_category = header.iter().position(|h| h == "category").unwrap_or(0);
	let csv_start = header.iter().position(|h| h == "start").unwrap_or(0);
	let csv_end = header.iter().position(|h| h == "end").unwrap_or(0);
	// the header is duration (hh:mm:ss) but match anything that starts with the duration
	let csv_duration = header.iter().position(|h| h.starts_with("duration"));

	let mut rows: Vec<EntryRow> = Vec::new();

	for (i, line) in lines.iter().enumerate().skip(1) {
		let line = line.trim();
		if line.is_empty() {
			continue;
		}

		let cols = parse_csv_line(line);
		let cell = |idx: usize| cols.get(idx).map(|c| c.trim()).unwrap_or("");

		let task = cell(csv_task).to_string();
		// an empty category defaults to Other
		let raw_category = cell(csv_category);
		let category = if raw_category.is_empty() {
			"Other".to_string()
		} else {
			raw_category.to_string()
		};
		let start_date = cell(csv_start).to_string();
		let end_raw = cell(csv_end);
		let from_column = match csv_duration {
			Some(idx) => parse_duration_hms(cell(idx)),
			None => 0,
		};

		let start_ms = parse_when(&start_date);
		let end_ms = if end_raw.is_empty() {
			None
		} else {
			parse_when(end_raw)
		};

		// the duration column is set, otherwise the two dates determine it
		let duration_ms = if from_column != 0 {
			from_column
		} else {
			match (start_ms, end_ms) {
				(Some(start), Some(end)) => (end - start).max(0),
				_ => 0,
			}
		};

		if task.is_empty() {
			return Err(format!("Row {i}: task is empty"));
		}
		if start_ms.is_none() {
			return Err(format!("Row {i}: invalid start date \"{start_date}\""));
		}
		if !end_raw.is_empty() && end_ms.is_none() {
			return Err(format!("Row {i}: invalid end date \"{end_raw}\""));
		}

		rows.push(EntryRow {
			task,
			category,
			start_date,
			end_date: if end_raw.is_empty() {
				None
			} else {
				Some(end_raw.to_string())
			},
			duration_ms,
		});
	}

	if rows.is_empty() {
		return Err("No valid rows found in CSV".to_string());
	}

	let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

	if mode == "replace" {
		tx.execute("DELETE FROM time_entries", [])
			.map_err(|e| e.to_string())?;
	}

	let mut stmt = tx
		.prepare(
			"INSERT INTO time_entries (task, category, start_date, end_date, duration_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
		)
		.map_err(|e| e.to_string())?;

	let mut inserted = 0;
	for row in &rows {
		inserted += stmt
			.execute(rusqlite::params![
				row.task,
				row.category,
				row.start_date,
				row.end_date,
				row.duration_ms
			])
			.map_err(|e| e.to_string())?;
	}

	drop(stmt);
	tx.commit().map_err(|e| e.to_string())?;

	Ok(inserted)
}
