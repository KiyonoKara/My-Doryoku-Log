<script lang="ts">
	import { dialogStore } from '$lib/stores/dialog.svelte';

	const dialog = $derived(dialogStore.pending);

	let element = $state<HTMLDialogElement | null>(null);
	$effect(() => {
		const el = element;
		if (!el) {
			return;
		}

		if (dialog && !el.open) {
			el.showModal();
		} else if (!dialog && el.open) {
			el.close();
		}
	});

	function handleCancel(event: Event) {
		event.preventDefault();
		dialogStore.answer(false);
	}
</script>

<dialog bind:this={element} class="dialog" oncancel={handleCancel} aria-labelledby="dialog-message">
	{#if dialog}
		<p class="dialog__message" id="dialog-message">{dialog.message}</p>

		<div class="dialog__actions">
			{#if dialog.cancelLabel}
				<!-- design choice: hitting Enter on the dialog never deletes -->
				<button
					type="button"
					class="cancel-btn dialog__btn"
					onclick={() => dialogStore.answer(false)}
				>
					{dialog.cancelLabel}
				</button>
			{/if}

			<button
				type="button"
				class="{dialog.danger ? 'delete-btn' : 'save-btn'} dialog__btn"
				onclick={() => dialogStore.answer(true)}
			>
				{dialog.confirmLabel}
			</button>
		</div>
	{/if}
</dialog>

<style>
	.dialog {
		border: 1px solid var(--border);
		border-radius: var(--radius-lg);
		background: var(--card-grad-top);
		color: var(--text-primary);
		box-shadow: var(--shadow-3);
		padding: 1.25rem 1.4rem;
		width: min(420px, calc(100vw - 3rem));
	}

	.dialog::backdrop {
		background: rgba(6, 12, 22, 0.55);
		backdrop-filter: blur(2px);
	}

	.dialog__message {
		margin: 0 0 1.1rem;
		font-size: 0.95rem;
		line-height: 1.5;
		color: var(--text-primary);
	}

	.dialog__actions {
		display: flex;
		justify-content: flex-end;
		gap: 0.5rem;
	}

	.dialog__btn {
		padding: 0.42rem 0.95rem;
		font-size: 0.85rem;
	}
</style>
