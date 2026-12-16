<script lang="ts">
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { FolderOpen, ImagePlus, Upload } from 'lucide-svelte';
	import { onDestroy, onMount } from 'svelte';
	import { isSupportedImagePath, isTauriRuntime, pickImageFile } from '$lib/api/tauri';
	import { appState } from '$lib/stores/appState.svelte';

	let {
		title = 'Déposez une image ici',
		subtitle = 'PNG, JPG, JPEG ou WebP · Traitement 100 % local sur votre machine',
		buttonLabel = 'Ouvrir une image',
		multiple = false,
		onFilesSelected,
		onPickCustom
	}: {
		title?: string;
		subtitle?: string;
		buttonLabel?: string;
		multiple?: boolean;
		onFilesSelected: (paths: string[]) => void;
		onPickCustom?: () => Promise<void> | void;
	} = $props();

	let isDragging = $state(false);
	let unlistenDrop: (() => void) | null = null;

	function handleDroppedPaths(paths: string[]): void {
		const valid = paths.filter((p) => isSupportedImagePath(p));
		if (valid.length === 0) {
			appState.addToast(
				'error',
				'Format non pris en charge',
				'Utilisez des images PNG, JPG, JPEG ou WebP.'
			);
			return;
		}
		onFilesSelected(multiple ? valid : [valid[0]!]);
	}

	async function handleBrowseClick(): Promise<void> {
		if (onPickCustom) {
			await onPickCustom();
			return;
		}
		if (!isTauriRuntime()) {
			appState.addToast(
				'error',
				'Environnement Tauri requis',
				'Lancez Kuto avec « npm run tauri dev » pour sélectionner un fichier local.'
			);
			return;
		}
		const chosen = await pickImageFile();
		if (chosen) {
			handleDroppedPaths([chosen]);
		}
	}

	onMount(() => {
		if (!isTauriRuntime()) return;

		void getCurrentWebview()
			.onDragDropEvent((event) => {
				const type = event.payload.type;
				if (type === 'enter' || type === 'over') {
					isDragging = true;
				} else if (type === 'leave') {
					isDragging = false;
				} else if (type === 'drop') {
					isDragging = false;
					if (event.payload.paths.length > 0) {
						handleDroppedPaths(event.payload.paths);
					}
				}
			})
			.then((fn) => {
				unlistenDrop = fn;
			});
	});

	onDestroy(() => {
		if (unlistenDrop) {
			unlistenDrop();
			unlistenDrop = null;
		}
	});
</script>

<div
	role="region"
	aria-label="Zone de dépôt d'images"
	class="flex w-full max-w-xl flex-col items-center justify-center rounded-2xl border-2 border-dashed p-12 text-center transition-all duration-150 {isDragging
		? 'scale-[1.01] border-[#00D8FF] bg-[#00D8FF]/8 shadow-[0_0_32px_-8px_rgba(0,216,255,0.35)]'
		: 'border-zinc-800 bg-zinc-900/40 hover:border-zinc-700'}"
>
	<div
		class="flex h-14 w-14 items-center justify-center rounded-2xl transition-colors {isDragging
			? 'bg-[#00D8FF]/20 text-[#00D8FF]'
			: 'bg-[#00D1B2]/12 text-[#00D1B2]'}"
	>
		{#if isDragging}
			<ImagePlus class="h-7 w-7" />
		{:else}
			<Upload class="h-6 w-6" />
		{/if}
	</div>

	<h2 class="mt-5 max-w-md text-balance text-base font-semibold text-zinc-100">
		{isDragging ? 'Relâchez pour charger' : title}
	</h2>
	<p class="mt-1.5 max-w-md text-balance text-xs leading-relaxed text-zinc-400">
		{subtitle}
	</p>

	<button
		type="button"
		onclick={handleBrowseClick}
		class="mt-6 inline-flex items-center gap-2 rounded-lg bg-[#00D1B2] px-4 py-2.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-[#00E5C3] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF]"
	>
		<FolderOpen class="h-4 w-4" />
		{buttonLabel}
	</button>

	<p class="mt-4 font-mono text-[11px] text-zinc-500">
		Glisser-déposer natif · PNG · JPG · WebP
	</p>
</div>
