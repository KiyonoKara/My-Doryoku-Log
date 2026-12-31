import type { PageLoad } from './$types';
import { readList } from '$lib/utils/tauri';
import type { Transaction } from '$lib/types/finance';

// page is only a view component
// Tauri sorts the arrays
export const load: PageLoad = async () => {
	const transactions = await readList<Transaction>('list_transactions');
	return { transactions };
};
