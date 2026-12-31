import type { PageLoad } from './$types';
import { readList } from '$lib/utils/tauri';
import type { TimeEntry } from '$lib/types/time';

// page is only a view component
// Tauri sorts the arrays
export const load: PageLoad = async () => {
	const entries = await readList<TimeEntry>('list_time_entries');
	return { entries };
};
