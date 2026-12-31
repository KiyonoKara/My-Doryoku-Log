import { invoke } from '@tauri-apps/api/core';

/**
 * Check whether the page is running inside the Tauri shell.
 * The record is read over Tauri's IPC, so running "pnpm run dev" in the browser has nothing.
 * Checking this prevents callers from repeating the test.
 */
export const hasTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/**
 * Read a list out of Rust or give back an empty one when there is no shell to call.
 * An empty list reads as an empty record which should never show on this app.
 * @param command
 * @param args
 */
export async function readList<T>(command: string, args?: Record<string, unknown>): Promise<T[]> {
	if (!hasTauri) {
		console.warn(
			`[doryoku] No Tauri runtime, "${command}" cannot run. Use \`pnpm run tauri dev\` to see the record.`
		);
		return [];
	}

	return invoke<T[]>(command, args);
}
