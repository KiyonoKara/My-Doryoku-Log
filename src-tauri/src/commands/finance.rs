use std::sync::Mutex;

use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

/// row schema of the transactions table
#[derive(Serialize)]
pub struct Transaction {
	pub id: i64,
	pub date: String,
	pub amount: f64,
	pub category: String,
	// keep json key as 'type'
	pub r#type: String,
	pub description: Option<String>,
}

/// Show newest first to oldest transactions
#[tauri::command]
pub fn list_transactions(db: State<'_, Mutex<Connection>>) -> Result<Vec<Transaction>, String> {
	let conn = db.lock().map_err(|e| e.to_string())?;

	let mut stmt = conn
		.prepare(
			"SELECT id, date, amount, category, type, description
			 FROM transactions
			 ORDER BY date DESC, id DESC",
		)
		.map_err(|e| e.to_string())?;

	let rows = stmt
		.query_map([], |row| {
			Ok(Transaction {
				id: row.get(0)?,
				date: row.get(1)?,
				amount: row.get(2)?,
				category: row.get(3)?,
				r#type: row.get(4)?,
				description: row.get(5)?,
			})
		})
		.map_err(|e| e.to_string())?
		.collect::<rusqlite::Result<Vec<_>>>()
		.map_err(|e| e.to_string())?;

	Ok(rows)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_json_key_is_type() {
		let tx = Transaction {
			id: 1,
			date: "2026-01-01".to_string(),
			amount: 1.0,
			category: "Other".to_string(),
			r#type: "expense".to_string(),
			description: None,
		};
		let json = serde_json::to_string(&tx).unwrap();
		assert_eq!(
			json,
			r#"{"id":1,"date":"2026-01-01","amount":1.0,"category":"Other","type":"expense","description":null}"#
		);
	}
}

/// insert new transaction and return row id
#[tauri::command]
pub fn create_transaction(
	db: State<'_, Mutex<Connection>>,
	date: String,
	amount: f64,
	category: String,
	r#type: String,
	description: Option<String>,
) -> Result<i64, String> {
	let conn = db.lock().map_err(|e| e.to_string())?;

	conn.execute(
		"INSERT INTO transactions (date, amount, category, type, description) VALUES (?1, ?2, ?3, ?4, ?5)",
		rusqlite::params![date, amount, category, r#type, description],
	)
	.map_err(|e| e.to_string())?;

	Ok(conn.last_insert_rowid())
}

/// update all columns of a transaction by id
#[tauri::command]
pub fn update_transaction(
	db: State<'_, Mutex<Connection>>,
	id: i64,
	date: String,
	amount: f64,
	category: String,
	r#type: String,
	description: Option<String>,
) -> Result<(), String> {
	let conn = db.lock().map_err(|e| e.to_string())?;

	conn.execute(
		"UPDATE transactions SET date = ?1, amount = ?2, category = ?3, type = ?4, description = ?5 WHERE id = ?6",
		rusqlite::params![date, amount, category, r#type, description, id],
	)
	.map_err(|e| e.to_string())?;

	Ok(())
}

/// drop a single transaction by id
#[tauri::command]
pub fn delete_transaction(db: State<'_, Mutex<Connection>>, id: i64) -> Result<(), String> {
	let conn = db.lock().map_err(|e| e.to_string())?;

	conn.execute("DELETE FROM transactions WHERE id = ?1", rusqlite::params![id])
		.map_err(|e| e.to_string())?;

	Ok(())
}

/// bulk delete transactions by selected ids
#[tauri::command]
pub fn bulk_delete_transactions(
	db: State<'_, Mutex<Connection>>,
	ids: Vec<i64>,
) -> Result<usize, String> {
	let conn = db.lock().map_err(|e| e.to_string())?;

	let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

	let mut stmt = tx
		.prepare("DELETE FROM transactions WHERE id = ?1")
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
