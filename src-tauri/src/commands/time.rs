use std::sync::Mutex;

use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use tauri::State;

use crate::commands::time_csv::parse_when;

/// MAX_TASK_LENGTH from src/lib/types/time.ts
const MAX_TASK_LENGTH: usize = 50;

/// TIME_CATEGORIES from src/lib/types/time.ts
const TIME_CATEGORIES: [&str; 10] = [
	"Work",
	"Coding",
	"Study",
	"Exercise",
	"Chores",
	"Errands",
	"Reading",
	"Drawing",
	"Break",
	"Other",
];

/// row schema of the time entries table
#[derive(Serialize)]
pub struct TimeEntry {
	pub id: i64,
	pub task: String,
	pub category: String,
	pub start_date: String,
	pub end_date: Option<String>,
	pub duration_ms: i64,
}

/// what start_timer hands back to the ui
#[derive(Serialize)]
pub struct StartData {
	pub success: bool,
	pub id: i64,
	pub start_date: String,
	pub message: String,
}

/// list every time entry, newest start date first
#[tauri::command]
pub fn list_time_entries(db: State<'_, Mutex<Connection>>) -> Result<Vec<TimeEntry>, String> {
	let conn = db.lock().map_err(|e| e.to_string())?;

	let mut stmt = conn
		.prepare(
			"SELECT id, task, category, start_date, end_date, duration_ms
			 FROM time_entries
			 ORDER BY start_date DESC, id DESC",
		)
		.map_err(|e| e.to_string())?;

	let rows = stmt
		.query_map([], |row| {
			Ok(TimeEntry {
				id: row.get(0)?,
				task: row.get(1)?,
				category: row.get(2)?,
				start_date: row.get(3)?,
				end_date: row.get(4)?,
				duration_ms: row.get(5)?,
			})
		})
		.map_err(|e| e.to_string())?
		.collect::<rusqlite::Result<Vec<_>>>()
		.map_err(|e| e.to_string())?;

	Ok(rows)
}

/// Read the end date of an entry.
/// None means no row has that id, Some(None) means the entry is still running, and Some(Some(date)) means
/// it stopped at that date.
/// query_row reports a missing row as an error, and .optional() turns it into None so a missing row is separate
/// from a failure.
fn stored_end(conn: &Connection, id: i64) -> Result<Option<Option<String>>, String> {
	conn.query_row(
		"SELECT end_date FROM time_entries WHERE id = ?1",
		rusqlite::params![id],
		|row| row.get::<_, Option<String>>(0),
	)
	.optional()
	.map_err(|e| e.to_string())
}

/// start a timer by inserting a running entry, and return its id and start timestamp
#[tauri::command]
pub fn start_timer(
	db: State<'_, Mutex<Connection>>,
	task: String,
	category: String,
) -> Result<StartData, String> {
	let task = task.trim().to_string();
	if task.is_empty() {
		return Err("Task name required".to_string());
	}
	if task.chars().count() > MAX_TASK_LENGTH {
		return Err(format!(
			"Task name cannot be longer than {MAX_TASK_LENGTH} characters"
		));
	}

	// an unset category defaults to Other
	let category = category.trim().to_string();
	let category = if category.is_empty() {
		"Other".to_string()
	} else {
		category
	};

	// normalize date
	let start_date = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);

	let conn = db.lock().map_err(|e| e.to_string())?;

	conn.execute(
		"INSERT INTO time_entries (task, category, start_date, end_date, duration_ms)
		 VALUES (?1, ?2, ?3, NULL, 0)",
		rusqlite::params![task, category, start_date],
	)
	.map_err(|e| e.to_string())?;

	Ok(StartData {
		success: true,
		id: conn.last_insert_rowid(),
		start_date,
		message: "Timer started".to_string(),
	})
}

/// stop a timer and store its duration
#[tauri::command]
pub fn stop_timer(
	db: State<'_, Mutex<Connection>>,
	id: i64,
	duration_ms: Option<f64>,
) -> Result<(), String> {
	let conn = db.lock().map_err(|e| e.to_string())?;

	let start_date = conn
		.query_row(
			"SELECT start_date FROM time_entries WHERE id = ?1",
			rusqlite::params![id],
			|row| row.get::<_, String>(0),
		)
		.optional()
		.map_err(|e| e.to_string())?
		.ok_or_else(|| "Entry not found".to_string())?;

	let end_date = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);

	let measured = duration_ms.filter(|ms| ms.is_finite() && *ms > 0.0);
	let duration_ms = match measured {
		Some(ms) => ms as i64,
		None => match (parse_when(&start_date), parse_when(&end_date)) {
			(Some(start), Some(end)) => (end - start).max(0),
			_ => 0,
		},
	};

	conn.execute(
		"UPDATE time_entries SET end_date = ?1, duration_ms = ?2 WHERE id = ?3",
		rusqlite::params![end_date, duration_ms, id],
	)
	.map_err(|e| e.to_string())?;

	Ok(())
}

/// update all columns of a time entry by id
#[tauri::command]
pub fn update_time_entry(
	db: State<'_, Mutex<Connection>>,
	id: i64,
	task: String,
	category: String,
	start_date: String,
	end_date: Option<String>,
	duration_ms: Option<f64>,
) -> Result<(), String> {
	let task = task.trim().to_string();
	if task.is_empty() {
		return Err("Task name required".to_string());
	}

	let category = category.trim().to_string();
	if !TIME_CATEGORIES.contains(&category.as_str()) {
		return Err("Invalid category".to_string());
	}

	let start_date = start_date.trim().to_string();
	if start_date.is_empty() {
		return Err("Start date required".to_string());
	}
	let start_ms = parse_when(&start_date).ok_or_else(|| "Invalid start date".to_string())?;

	// an end date that's there but blank means the field was cleared
	// which isn't the same as never being saved on frame one
	let end_date = end_date
		.map(|date| date.trim().to_string())
		.filter(|date| !date.is_empty());
	let end_ms = match &end_date {
		Some(date) => Some(parse_when(date).ok_or_else(|| "Invalid end date".to_string())?),
		None => None,
	};

	let conn = db.lock().map_err(|e| e.to_string())?;

	match stored_end(&conn, id)? {
		None => return Err("Entry not found".to_string()),
		Some(None) => return Err("Stop the timer before editing this entry".to_string()),
		Some(Some(_)) => {}
	}

	// the two dates determine the duration when it ends
	// Otherwise the submitted value does it if valid
	let duration_ms = match end_ms {
		Some(end) => (end - start_ms).max(0),
		None => match duration_ms {
			Some(ms) if ms.is_finite() && ms >= 0.0 => ms as i64,
			_ => 0,
		},
	};

	conn.execute(
		"UPDATE time_entries
		 SET task = ?1, category = ?2, start_date = ?3, end_date = ?4, duration_ms = ?5
		 WHERE id = ?6",
		rusqlite::params![task, category, start_date, end_date, duration_ms, id],
	)
	.map_err(|e| e.to_string())?;

	Ok(())
}

/// drop a finished entry by id and won't drop anything that's still running
#[tauri::command]
pub fn delete_time_entry(db: State<'_, Mutex<Connection>>, id: i64) -> Result<(), String> {
	let conn = db.lock().map_err(|e| e.to_string())?;

	match stored_end(&conn, id)? {
		None => return Err("Entry not found".to_string()),
		Some(None) => return Err("Stop the timer before deleting".to_string()),
		Some(Some(_)) => {}
	}

	conn.execute(
		"DELETE FROM time_entries WHERE id = ?1",
		rusqlite::params![id],
	)
	.map_err(|e| e.to_string())?;

	Ok(())
}

/// bulk delete time entries by selected ids
#[tauri::command]
pub fn bulk_delete_time_entries(
	db: State<'_, Mutex<Connection>>,
	ids: Vec<i64>,
) -> Result<usize, String> {
	if ids.is_empty() {
		return Err("No valid IDs provided".to_string());
	}

	let conn = db.lock().map_err(|e| e.to_string())?;

	let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

	// the batch is refused if any one of them is still running
	//  the timer never loses the row it's writing to
	let mut check = tx
		.prepare("SELECT end_date FROM time_entries WHERE id = ?1")
		.map_err(|e| e.to_string())?;

	for id in &ids {
		let end: Option<Option<String>> = check
			.query_row(rusqlite::params![id], |row| row.get(0))
			.optional()
			.map_err(|e| e.to_string())?;

		// an id not in the table is not a running entry
		if let Some(None) = end {
			return Err("Stop the timer before deleting".to_string());
		}
	}

	drop(check);

	let mut stmt = tx
		.prepare("DELETE FROM time_entries WHERE id = ?1")
		.map_err(|e| e.to_string())?;

	let mut removed = 0;
	for id in ids {
		removed += stmt
			.execute(rusqlite::params![id])
			.map_err(|e| e.to_string())?;
	}

	drop(stmt);
	tx.commit().map_err(|e| e.to_string())?;

	Ok(removed)
}
