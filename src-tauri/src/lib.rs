mod commands;
mod db;

use std::sync::Mutex;

use tauri::Manager;

pub fn run() {
	tauri::Builder::default()
		.plugin(tauri_plugin_dialog::init())
		.plugin(tauri_plugin_opener::init())
		.setup(|app| {
			// open the database once and hold it for the duration of the app
			let data_dir = app.path().app_data_dir()?;
			let db_path = db::resolve_path(&data_dir);
			eprintln!("[db] opening {}", db_path.display());

			let conn = db::open(&db_path)?;
			let migrations = db::migrations_dir(app.handle());
			eprintln!("[db] migrations from {}", migrations.display());

			db::migrate(&conn, &db_path, &migrations)?;
			eprintln!("[db] migrations ok");

			app.manage(Mutex::new(conn));
			Ok(())
		})
		.invoke_handler(tauri::generate_handler![
			// all commands are in this call since a second invoke_handler replaces this one
			commands::finance::list_transactions,
			commands::finance::create_transaction,
			commands::finance::update_transaction,
			commands::finance::delete_transaction,
			commands::finance::bulk_delete_transactions,
			commands::time::list_time_entries,
			commands::time::start_timer,
			commands::time::stop_timer,
			commands::time::update_time_entry,
			commands::time::delete_time_entry,
			commands::time::bulk_delete_time_entries,
			commands::csv::import_transactions_csv,
			commands::csv::save_csv,
			commands::time_csv::import_time_entries_csv,
		])
		.run(tauri::generate_context!())
		.expect("error while running the app");
}
