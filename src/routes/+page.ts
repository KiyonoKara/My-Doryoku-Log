import type { PageLoad } from './$types';
import { invoke } from '@tauri-apps/api/core';
import type { Transaction } from '$lib/types/finance';
import type { TimeEntry } from '$lib/types/time';

// page is only a view component
// Tauri sorts the arrays
export const load: PageLoad = async () => {
	const transactions = await invoke<Transaction[]>('list_transactions');
	const timeEntries = await invoke<TimeEntry[]>('list_time_entries');
	return { transactions, timeEntries };
};
