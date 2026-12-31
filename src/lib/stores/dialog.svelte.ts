// dialog store
type Pending = {
	message: string;
	confirmLabel: string;
	cancelLabel: string | null;
	danger: boolean;
	resolve: (ok: boolean) => void;
};

export type DialogOptions = {
	confirmLabel?: string;
	cancelLabel?: string | null;
	danger?: boolean;
};

// dialog for handlers to ask for conformation
// this is the alternative to confirm() and alert() from webview
function createDialogStore() {
	// raw, because the pending dialog is always replaced whole rather than mutated
	let pending = $state.raw<Pending | null>(null);

	function ask(message: string, options: DialogOptions = {}): Promise<boolean> {
		return new Promise((resolve) => {
			pending = {
				message,
				confirmLabel: options.confirmLabel ?? 'Confirm',
				// null cancel label is a plain message box with one button
				cancelLabel: options.cancelLabel === undefined ? 'Cancel' : options.cancelLabel,
				danger: options.danger ?? false,
				resolve
			};
		});
	}

	function answer(ok: boolean) {
		const asking = pending;
		pending = null;
		asking?.resolve(ok);
	}

	return {
		get pending() {
			return pending;
		},
		ask,
		answer
	};
}

export const dialogStore = createDialogStore();

/**
 * Ask the user and return true only when confirmed
 * @param message
 * @param options
 */
export function askConfirm(message: string, options?: DialogOptions): Promise<boolean> {
	return dialogStore.ask(message, options);
}

/**
 * Alert the user and finish when confirmed to dismiss it
 * @param message
 * @param options
 */
export function showMessage(message: string, options?: DialogOptions): Promise<boolean> {
	return dialogStore.ask(message, { confirmLabel: 'OK', cancelLabel: null, ...options });
}
