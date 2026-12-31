export const TIME_CATEGORIES = [
	'Work',
	'Coding',
	'Study',
	'Exercise',
	'Chores',
	'Errands',
	'Reading',
	'Drawing',
	'Break',
	'Other'
] as const;

export const MONTH_NAMES = [
	'January',
	'February',
	'March',
	'April',
	'May',
	'June',
	'July',
	'August',
	'September',
	'October',
	'November',
	'December'
];

export const MAX_TASK_LENGTH = 50;

export type TimeCategory = (typeof TIME_CATEGORIES)[number];

// time record
export type TimeEntry = {
	id: number;
	task: string;
	category: string;
	start_date: string;
	end_date: string | null;
	duration_ms: number;
};
