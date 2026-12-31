use std::sync::Mutex;

use rusqlite::Connection;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

/// split csv line into fields
pub fn parse_csv_line(line: &str) -> Vec<String> {
	let chars: Vec<char> = line.chars().collect();
	let mut result: Vec<String> = Vec::new();
	let mut cur = String::new();
	let mut in_q = false;

	let mut i = 0;
	while i < chars.len() {
		let ch = chars[i];
		if in_q {
			if ch == '"' && chars.get(i + 1) == Some(&'"') {
				cur.push('"');
				i += 1;
			} else if ch == '"' {
				in_q = false;
			} else {
				cur.push(ch);
			}
		} else if ch == '"' {
			in_q = true;
		} else if ch == ',' {
			result.push(std::mem::take(&mut cur));
		} else {
			cur.push(ch);
		}
		i += 1;
	}

	result.push(cur);
	result
}

/// check for yyyy-mm-dd date
pub(crate) fn is_ymd(date: &str) -> bool {
	let bytes = date.as_bytes();
	if bytes.len() != 10 {
		return false;
	}

	for (idx, b) in bytes.iter().enumerate() {
		if matches!(idx, 0..=3 | 5..=6 | 8..=9) {
			if !b.is_ascii_digit() {
				return false;
			}
		} else if *b != b'-' {
			return false;
		}
	}
	true
}

/// an empty cell is 0
fn parse_number(raw: &str) -> Option<f64> {
	if raw.is_empty() {
		return Some(0.0);
	}

	let value: f64 = raw.parse().ok()?;
	if value.is_finite() {
		Some(value)
	} else {
		None
	}
}

/// csv row struct to validate data
struct CsvRow {
	date: String,
	amount: f64,
	category: String,
	kind: String,
	description: Option<String>,
}

/// parse the csv text and write every valid row
/// Modes: replace or append
#[tauri::command]
pub fn import_transactions_csv(
	db: State<'_, Mutex<Connection>>,
	text: String,
	mode: String,
) -> Result<usize, String> {
	// only two modes are allowed
	if mode != "append" && mode != "replace" {
		return Err("Invalid mode".to_string());
	}

	let conn = db.lock().map_err(|e| e.to_string())?;

	// normalize line endings before splitting
	let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
	let lines: Vec<&str> = normalized.split('\n').collect();

	let header: Vec<String> = parse_csv_line(lines.first().copied().unwrap_or(""))
		.iter()
		.map(|h| h.trim().to_lowercase())
		.collect();

	let required = ["date", "amount", "category", "type"];
	for col in required {
		if !header.iter().any(|h| h == col) {
			return Err(format!("Missing required column: {col}"));
		}
	}

	let csv_date = header.iter().position(|h| h == "date").unwrap_or(0);
	let csv_amount = header.iter().position(|h| h == "amount").unwrap_or(0);
	let csv_category = header.iter().position(|h| h == "category").unwrap_or(0);
	let csv_type = header.iter().position(|h| h == "type").unwrap_or(0);
	let csv_description = header.iter().position(|h| h == "description");

	let mut rows: Vec<CsvRow> = Vec::new();

	for (i, line) in lines.iter().enumerate().skip(1) {
		let line = line.trim();
		if line.is_empty() {
			continue;
		}

		let cols = parse_csv_line(line);
		let cell = |idx: usize| cols.get(idx).map(|c| c.trim()).unwrap_or("");

		let date = cell(csv_date).to_string();
		let amount_raw = cell(csv_amount);
		let category = cell(csv_category).to_string();
		let tr_type = cell(csv_type).to_lowercase();
		let description = match csv_description {
			Some(idx) => {
				let value = cell(idx);
				if value.is_empty() {
					None
				} else {
					Some(value.to_string())
				}
			}
			None => None,
		};

		// validate date
		if date.is_empty() || !is_ymd(&date) {
			return Err(format!("Row {i}: invalid date \"{date}\""));
		}

		// check values
		let amount = match parse_number(amount_raw) {
			Some(value) => value,
			None => return Err(format!("Row {i}: invalid amount \"{amount_raw}\"")),
		};
		if amount < 0.0 {
			return Err(format!("Row {i}: invalid amount \"{amount_raw}\""));
		}
		if tr_type != "income" && tr_type != "expense" {
			return Err(format!("Row {i}: invalid type \"{tr_type}\""));
		}
		if category.is_empty() {
			return Err(format!("Row {i}: category is empty"));
		}

		rows.push(CsvRow {
			date,
			amount,
			category,
			kind: tr_type,
			description,
		});
	}

	if rows.is_empty() {
		return Err("No valid rows found in CSV".to_string());
	}

	let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

	// replacing with csv data wipes the table before inserting
	if mode == "replace" {
		tx.execute("DELETE FROM transactions", [])
			.map_err(|e| e.to_string())?;
	}

	let mut stmt = tx
		.prepare(
			"INSERT INTO transactions (date, amount, category, type, description) VALUES (?1, ?2, ?3, ?4, ?5)",
		)
		.map_err(|e| e.to_string())?;

	let mut inserted = 0;
	for row in &rows {
		inserted += stmt
			.execute(rusqlite::params![
				row.date,
				row.amount,
				row.category,
				row.kind,
				row.description
			])
			.map_err(|e| e.to_string())?;
	}

	drop(stmt);
	tx.commit().map_err(|e| e.to_string())?;

	Ok(inserted)
}

/// get location for saving the file, if there's nothing, the user closed the dialog
#[tauri::command]
pub async fn save_csv(
	app: tauri::AppHandle,
	contents: String,
	filename: String,
) -> Result<Option<String>, String> {
	// blocking_save_file goes to the blocking pool since it shouldn't run on the main thread
	let picked = tauri::async_runtime::spawn_blocking(move || {
		app.dialog()
			.file()
			.set_title("Save CSV")
			.set_file_name(filename)
			.add_filter("CSV", &["csv"])
			.blocking_save_file()
	})
	.await
	.map_err(|e| e.to_string())?;

	let Some(file_path) = picked else {
		return Ok(None);
	};

	let path = file_path.into_path().map_err(|e| e.to_string())?;
	std::fs::write(&path, contents).map_err(|e| e.to_string())?;

	Ok(Some(path.display().to_string()))
}
