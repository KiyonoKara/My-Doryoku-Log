use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension};
use tauri::Manager;

// make dev point at a copy of the original local db
const DB_ENV: &str = "MAIN_DB";

// how many pre-migration snapshots to keep, matching the archived db-init.js
const MAX_BACKUPS: usize = 3;

/// resolve local db location in the package
/// MAIN_DB uses a copy
pub fn resolve_path(app_data_dir: &Path) -> PathBuf {
	if let Ok(path) = std::env::var(DB_ENV) {
		return PathBuf::from(path);
	}
	app_data_dir.join("local.db")
}

/// open connection for the duration of the app is open
pub fn open(path: &Path) -> Result<Connection> {
	if let Some(dir) = path.parent() {
		fs::create_dir_all(dir)
			.with_context(|| format!("could not create the data directory {}", dir.display()))?;
	}

	let conn =
		Connection::open(path).with_context(|| format!("could not open {}", path.display()))?;

	// execute_batch instead of using pragma_update since journal_mode
	// gives a row and pragma_update runs the statement through execute which doesn't return just one
	conn.execute_batch(
		"PRAGMA journal_mode = WAL;
		 PRAGMA foreign_keys = ON;",
	)?;

	Ok(conn)
}

/// Apply every drizzle/*.sql migration
/// The old electron db-init.js read the files to check if a database was migrated
pub fn migrate(conn: &Connection, db_path: &Path, migrations_dir: &Path) -> Result<()> {
	conn.execute_batch(
		"CREATE TABLE IF NOT EXISTS __app_migrations (
			id INTEGER PRIMARY KEY AUTOINCREMENT,
			name TEXT NOT NULL UNIQUE,
			applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
		)",
	)?;

	let mut applied: Vec<String> = {
		let mut stmt = conn.prepare("SELECT name FROM __app_migrations")?;
		let rows = stmt.query_map([], |row| row.get(0))?;
		rows.collect::<rusqlite::Result<Vec<String>>>()?
	};

	let mut files = migration_files(migrations_dir)?;
	// the filenames are numbered and sorted in ascending order
	files.sort();

	// a database built before the Tauri migration or made in dev with drizzle-kit push already has the tables
	// but no record of the first migration, running it would fail on "table already exists" so record it
	// without running it
	let has_app_tables = conn
		.query_row(
			"SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'transactions'",
			[],
			|_| Ok(()),
		)
		.optional()?
		.is_some();

	if applied.is_empty() && has_app_tables {
		if let Some(first) = files.first() {
			let name = migration_name(first);
			conn.execute(
				"INSERT OR IGNORE INTO __app_migrations (name) VALUES (?1)",
				[&name],
			)?;
			applied.push(name);
		}
	}

	// create a copy of the record before anything is allowed to change it
	let pending = files
		.iter()
		.filter(|file| !applied.contains(&migration_name(file)))
		.count();

	if pending > 0 && has_app_tables {
		backup(conn, db_path)?;
	}

	for file in files {
		let name = migration_name(&file);

		if applied.contains(&name) {
			continue;
		}

		let sql =
			fs::read_to_string(&file).with_context(|| format!("could not read {}", file.display()))?;

		// a failed migration must not leave the program claiming it ran
		let tx = conn.unchecked_transaction()?;
		tx.execute_batch(&sql)?;
		tx.execute("INSERT INTO __app_migrations (name) VALUES (?1)", [&name])?;
		tx.commit()?;
	}

	Ok(())
}

/// The migrations directory is drizzle which is also in the packaged bundle
pub fn migrations_dir(app: &tauri::AppHandle) -> PathBuf {
	if cfg!(debug_assertions) {
		return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../drizzle");
	}

	app.path()
		.resource_dir()
		.map(|dir| dir.join("drizzle"))
		.unwrap_or_else(|_| PathBuf::from("drizzle"))
}

/// Snapshot the record before pending migrations use it too keep the newest
fn backup(conn: &Connection, db_path: &Path) -> Result<()> {
	if !db_path.exists() {
		return Ok(());
	}

	conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;

	let backup_path = db_path.with_file_name(format!(
		"{}.pre-{}.bak",
		db_path
			.file_name()
			.unwrap_or_default()
			.to_string_lossy(),
		stamp()
	));

	fs::copy(db_path, &backup_path)
		.with_context(|| format!("could not back up to {}", backup_path.display()))?;
	eprintln!("[db] backed up the record to {}", backup_path.display());

	prune_backups(db_path)
}

/// Keep only the newest MAX_BACKUPS snapshots
/// The stamp is based on ISO so ascending sort puts the oldest first.
fn prune_backups(db_path: &Path) -> Result<()> {
	let Some(dir) = db_path.parent() else {
		return Ok(());
	};

	let prefix = format!(
		"{}.pre-",
		db_path.file_name().unwrap_or_default().to_string_lossy()
	);

	let mut backups: Vec<PathBuf> = fs::read_dir(dir)
		.with_context(|| format!("could not read {}", dir.display()))?
		.filter_map(|entry| entry.ok())
		.map(|entry| entry.path())
		.filter(|path| {
			let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
			name.starts_with(&prefix) && name.ends_with(".bak")
		})
		.collect();

	backups.sort();

	for stale in backups.iter().take(backups.len().saturating_sub(MAX_BACKUPS)) {
		fs::remove_file(stale).ok();
		eprintln!("[db] pruned old backup {}", stale.display());
	}

	Ok(())
}

/// Timestamp for a backup filename
fn stamp() -> String {
	Utc::now()
		.to_rfc3339_opts(SecondsFormat::Millis, true)
		.replace(':', "-")
		.replace('.', "-")
}

fn migration_files(dir: &Path) -> Result<Vec<PathBuf>> {
	let entries = fs::read_dir(dir)
		.with_context(|| format!("no migrations directory at {}", dir.display()))?;

	let files = entries
		.filter_map(|entry| entry.ok())
		.map(|entry| entry.path())
		.filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("sql"))
		.collect::<Vec<PathBuf>>();

	Ok(files)
}

fn migration_name(path: &Path) -> String {
	path.file_name()
		.expect("a file from read_dir always has a name")
		.to_string_lossy()
		.to_string()
}
