<script lang="ts">
	import { invoke } from '@tauri-apps/api/core';
	import { showMessage } from '$lib/stores/dialog.svelte';

	export let label: string = 'Export CSV';
	export let description: string = '';
	export let iconPath: string = '';
	export let filename: string = '';
	export let ariaLabel: string = 'Export to CSV';
	export let csvContent: string = '';

	// show the save dialog and write the file
	async function handleExport() {
		if (!csvContent) {
			await showMessage('No data to export');
			return;
		}

		try {
			// use the Tauri Rust command to save the CSV file
			await invoke('save_csv', {
				contents:
				csvContent, filename
			});
		} catch (error) {
			await showMessage(error instanceof Error ? error.message : String(error));
		}
	}
</script>

<button
	type="button"
	class="action-card action-button csv-export-btn"
	onclick={handleExport}
	aria-label={ariaLabel || label}
>
	<div class="action-card__content">
		{#if iconPath}
			<div class="action-card__icon">
				<img src={iconPath} alt="" aria-hidden="true" />
			</div>
		{/if}
		<div class="action-button__text">
			<h2>{label}</h2>
			{#if description}
				<p>{description}</p>
			{/if}
		</div>
	</div>
</button>

<style>
	.csv-export-btn {
		background: color-mix(in srgb, var(--bg-raised) 75%, var(--bg-surface) 30%);
	}

	.csv-export-btn:hover {
		background: color-mix(in srgb, var(--bg-raised) 85%, rgba(59, 176, 126, 0.15) 15%);
	}
</style>
