<script lang="ts">
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import {
		CheckCircle2,
		FolderOpen,
		Loader2,
		Maximize2,
		RotateCcw,
		Save,
		SlidersHorizontal,
		Sparkles,
		ZoomIn,
		ZoomOut
	} from 'lucide-svelte';
	import { onDestroy, onMount } from 'svelte';
	import {
		buildSuggestedExportName,
		exportImage,
		formatBytes,
		formatError,
		getFileName,
		isSupportedImagePath,
		isTauriRuntime,
		pickImageFile,
		pickSaveImagePath,
		processSingleImage,
		toAssetUrl
	} from '$lib/api/tauri';
	import ToggleSwitch from '$lib/components/ui/ToggleSwitch.svelte';
	import BgSwitcher from '$lib/components/workspace/BgSwitcher.svelte';
	import CompareSlider from '$lib/components/workspace/CompareSlider.svelte';
	import Dropzone from '$lib/components/workspace/Dropzone.svelte';
	import { appState } from '$lib/stores/appState.svelte';
	import type { ExportResult, OutputFormat, PreviewBg, ProcessImageResult } from '$lib/types';

	let sourcePath = $state<string | null>(null);
	let previewResult = $state<ProcessImageResult | null>(null);
	let lastExport = $state<ExportResult | null>(null);
	let previewLoading = $state(false);
	let exporting = $state(false);
	let isWindowDragging = $state(false);

	// Affichage
	let previewBg = $state<PreviewBg>('checkerboard');
	let zoom = $state<number>(1);

	// Réglages Optimiseur
	let exportFormat = $state<OutputFormat>('webp');
	let quality = $state<number>(85);
	let jpgBackgroundHex = $state<string>('#FFFFFF');
	let enableMaxWidth = $state<boolean>(false);
	let maxWidth = $state<number>(1600);
	let autoTrim = $state<boolean>(false);
	let alphaThreshold = $state<number>(10);
	let padding = $state<number>(0);

	let sourceUrl = $derived(sourcePath ? toAssetUrl(sourcePath) : null);
	let previewUrl = $derived(previewResult ? toAssetUrl(previewResult.preview_path) : null);
	let fileName = $derived(sourcePath ? getFileName(sourcePath) : '');

	let savingsPercent = $derived.by(() => {
		if (!previewResult || !lastExport || previewResult.original_bytes <= 0) return null;
		const diff = previewResult.original_bytes - lastExport.size_bytes;
		return (diff / previewResult.original_bytes) * 100;
	});

	let unlistenDrop: (() => void) | null = null;

	onMount(() => {
		if (!isTauriRuntime()) return;

		void getCurrentWebview()
			.onDragDropEvent((event) => {
				if (!sourcePath) return;
				const type = event.payload.type;
				if (type === 'enter' || type === 'over') {
					isWindowDragging = true;
				} else if (type === 'leave') {
					isWindowDragging = false;
				} else if (type === 'drop') {
					isWindowDragging = false;
					const valid = event.payload.paths.find((p) => isSupportedImagePath(p));
					if (valid) {
						void loadImage(valid);
					} else if (event.payload.paths.length > 0) {
						appState.addToast(
							'error',
							'Format non pris en charge',
							'Formats supportés : PNG, JPG, JPEG, WebP.'
						);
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

	async function loadImage(path: string): Promise<void> {
		sourcePath = path;
		previewResult = null;
		lastExport = null;
		zoom = 1;
		await refreshPreview();
	}

	async function handlePickAnother(): Promise<void> {
		const chosen = await pickImageFile();
		if (chosen) {
			await loadImage(chosen);
		}
	}

	function handleReset(): void {
		sourcePath = null;
		previewResult = null;
		lastExport = null;
		zoom = 1;
	}

	async function refreshPreview(): Promise<void> {
		if (!sourcePath || previewLoading) return;
		previewLoading = true;
		try {
			previewResult = await processSingleImage({
				input_path: sourcePath,
				remove_background: false,
				model_id: 'silueta',
				auto_trim: autoTrim,
				alpha_threshold: alphaThreshold,
				padding,
				max_width: enableMaxWidth && maxWidth > 0 ? Math.round(maxWidth) : null
			});
		} catch (err) {
			appState.addToast('error', 'Impossible de charger l’image', formatError(err), 6000);
		} finally {
			previewLoading = false;
		}
	}

	async function handleExport(): Promise<void> {
		if (!sourcePath || exporting) return;

		const defaultName = buildSuggestedExportName(sourcePath, '_opt', exportFormat);
		const destPath = await pickSaveImagePath(defaultName, exportFormat);
		if (!destPath) return;

		exporting = true;
		try {
			// Appliquer Auto-Trim / Padding / MaxWidth à jour si configurés
			const latestPreview = await processSingleImage({
				input_path: sourcePath,
				remove_background: false,
				model_id: 'silueta',
				auto_trim: autoTrim,
				alpha_threshold: alphaThreshold,
				padding,
				max_width: enableMaxWidth && maxWidth > 0 ? Math.round(maxWidth) : null
			});
			previewResult = latestPreview;

			const exported = await exportImage({
				source_path: latestPreview.preview_path,
				output_path: destPath,
				format: exportFormat,
				quality,
				background_hex: jpgBackgroundHex,
				max_width: enableMaxWidth && maxWidth > 0 ? Math.round(maxWidth) : null
			});

			lastExport = exported;
			appState.addToast(
				'success',
				'Image optimisée exportée',
				`${getFileName(exported.output_path)} · ${formatBytes(exported.size_bytes)}`
			);
		} catch (err) {
			appState.addToast('error', 'Échec de l’export', formatError(err), 6000);
		} finally {
			exporting = false;
		}
	}

	const bgPresets = [
		{ label: 'Blanc', hex: '#FFFFFF' },
		{ label: 'Noir', hex: '#09090B' },
		{ label: 'Gris clair', hex: '#F4F4F5' }
	];
</script>

<div class="flex h-full min-w-0 flex-1 overflow-hidden">
	<!-- Zone centrale -->
	<section class="relative flex min-w-0 flex-1 flex-col overflow-hidden bg-zinc-950">
		{#if !sourcePath || !sourceUrl}
			<div class="flex flex-1 items-center justify-center p-8">
				<Dropzone
					title="Déposez une image à optimiser"
					subtitle="Convertissez vers PNG, WebP ou JPG, redimensionnez sans perte de ratio et ajustez vos logos instantanément hors ligne."
					buttonLabel="Ouvrir une image"
					onFilesSelected={(paths) => {
						if (paths[0]) void loadImage(paths[0]);
					}}
				/>
			</div>
		{:else}
			<!-- Barre d'outils supérieure -->
			<div
				class="z-20 flex items-center justify-between gap-3 border-b border-zinc-800/80 bg-zinc-950/90 px-4 py-2.5 backdrop-blur-sm"
			>
				<BgSwitcher bind:value={previewBg} />

				<div class="flex items-center gap-1.5">
					<div class="inline-flex items-center rounded-lg border border-zinc-800 bg-zinc-900 p-0.5">
						<button
							type="button"
							onclick={() => (zoom = Math.max(0.5, Number((zoom - 0.25).toFixed(2))))}
							class="rounded-md p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
							title="Dézoomer"
							aria-label="Dézoomer"
						>
							<ZoomOut class="h-3.5 w-3.5" />
						</button>
						<button
							type="button"
							onclick={() => (zoom = 1)}
							class="px-2 font-mono text-[11px] text-zinc-300 hover:text-zinc-100"
						>
							{Math.round(zoom * 100)}%
						</button>
						<button
							type="button"
							onclick={() => (zoom = Math.min(2.5, Number((zoom + 0.25).toFixed(2))))}
							class="rounded-md p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
							title="Zoomer"
							aria-label="Zoomer"
						>
							<ZoomIn class="h-3.5 w-3.5" />
						</button>
						<button
							type="button"
							onclick={() => (zoom = 1)}
							class="rounded-md p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
							title="Ajuster"
							aria-label="Ajuster"
						>
							<Maximize2 class="h-3.5 w-3.5" />
						</button>
					</div>

					<button
						type="button"
						onclick={handlePickAnother}
						class="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-300 transition-colors hover:border-zinc-700 hover:text-zinc-100"
					>
						<FolderOpen class="h-3.5 w-3.5" />
						Ouvrir
					</button>

					<button
						type="button"
						onclick={handleReset}
						class="rounded-lg border border-zinc-800 bg-zinc-900 p-1.5 text-zinc-400 transition-colors hover:border-zinc-700 hover:text-zinc-100"
						title="Réinitialiser"
						aria-label="Réinitialiser"
					>
						<RotateCcw class="h-3.5 w-3.5" />
					</button>
				</div>
			</div>

			<!-- Canvas d'aperçu -->
			<div class="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden">
				<CompareSlider
					beforeSrc={sourceUrl}
					afterSrc={previewUrl}
					bg={previewBg}
					{zoom}
					mode="result"
				/>

				{#if isWindowDragging}
					<div
						class="pointer-events-none absolute inset-4 z-30 flex items-center justify-center rounded-2xl border-2 border-dashed border-[#00D8FF] bg-zinc-950/80 backdrop-blur-xs"
					>
						<p class="text-sm font-medium text-[#00D8FF]">
							Relâchez pour charger cette nouvelle image
						</p>
					</div>
				{/if}

				{#if previewLoading}
					<div
						class="absolute inset-0 z-30 flex items-center justify-center bg-zinc-950/60 backdrop-blur-xs"
					>
						<div class="flex items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-900 px-4 py-2.5">
							<Loader2 class="h-4 w-4 animate-spin text-[#00D8FF]" />
							<span class="text-xs text-zinc-200">Mise à jour de l’aperçu…</span>
						</div>
					</div>
				{/if}
			</div>

			<!-- Métadonnées inférieures -->
			<div
				class="flex flex-wrap items-center justify-between gap-2 border-t border-zinc-800/80 bg-zinc-950 px-4 py-2 font-mono text-xs text-zinc-400"
			>
				<span class="truncate text-zinc-300" title={sourcePath}>{fileName}</span>

				{#if previewResult}
					<div class="flex flex-wrap items-center gap-x-4 gap-y-1">
						<span>
							{previewResult.original_width}×{previewResult.original_height}
							{#if previewResult.width !== previewResult.original_width || previewResult.height !== previewResult.original_height}
								→ <span class="text-[#00D1B2]">{previewResult.width}×{previewResult.height} px</span>
							{:else}
								px
							{/if}
						</span>
						<span>Source : {formatBytes(previewResult.original_bytes)}</span>
						{#if lastExport}
							<span class="text-[#00D1B2]">
								Export : {formatBytes(lastExport.size_bytes)}
								{#if savingsPercent !== null}
									({savingsPercent >= 0 ? `-${savingsPercent.toFixed(0)}%` : `+${Math.abs(savingsPercent).toFixed(0)}%`})
								{/if}
							</span>
						{/if}
					</div>
				{/if}
			</div>
		{/if}
	</section>

	<!-- Inspecteur droit (300px) -->
	<aside class="flex h-full w-[300px] shrink-0 flex-col border-l border-zinc-800 bg-zinc-900">
		<div class="flex-1 space-y-5 overflow-y-auto p-4">
			<!-- Format & Qualité -->
			<div class="space-y-3">
				<div class="flex items-center gap-1.5">
					<SlidersHorizontal class="h-3.5 w-3.5 text-[#00D8FF]" />
					<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
						Format &amp; Compression
					</h2>
				</div>

				<div class="grid grid-cols-3 gap-1 rounded-lg border border-zinc-800 bg-zinc-950 p-1">
					{#each ['png', 'webp', 'jpg'] as fmt (fmt)}
						<button
							type="button"
							onclick={() => (exportFormat = fmt as OutputFormat)}
							class="rounded-md py-1.5 font-mono text-xs uppercase transition-colors {exportFormat ===
							fmt
								? 'bg-[#00D1B2] font-semibold text-zinc-950'
								: 'text-zinc-400 hover:text-zinc-200'}"
						>
							{fmt}
						</button>
					{/each}
				</div>

				{#if exportFormat !== 'png'}
					<div class="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="text-zinc-300">Qualité</span>
							<span class="font-mono text-[#00D8FF]">{quality} %</span>
						</div>
						<input
							type="range"
							min={1}
							max={100}
							step={1}
							bind:value={quality}
							class="w-full accent-[#00D1B2]"
						/>
						<div class="flex justify-between font-mono text-[10px] text-zinc-500">
							<span>Léger</span>
							<span>Équilibré</span>
							<span>Max</span>
						</div>
					</div>
				{:else}
					<p class="rounded-lg border border-zinc-800/80 bg-zinc-950/50 p-2.5 text-[11px] text-zinc-400">
						PNG conserve la transparence alpha sans perte (idéal logos et assets UI).
					</p>
				{/if}

				{#if exportFormat === 'jpg'}
					<div class="space-y-2 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="text-zinc-300">Fond si transparent</span>
							<span class="font-mono text-[11px] text-zinc-400">{jpgBackgroundHex}</span>
						</div>
						<div class="flex items-center gap-2">
							{#each bgPresets as preset (preset.hex)}
								<button
									type="button"
									onclick={() => (jpgBackgroundHex = preset.hex)}
									title={preset.label}
									class="h-6 w-6 rounded-md border transition-transform hover:scale-105 {jpgBackgroundHex.toUpperCase() ===
									preset.hex
										? 'border-[#00D1B2] ring-2 ring-[#00D1B2]/40'
										: 'border-zinc-700'}"
									style="background-color: {preset.hex};"
								></button>
							{/each}
							<input
								type="color"
								bind:value={jpgBackgroundHex}
								aria-label="Couleur de fond JPEG"
								class="h-6 w-8 cursor-pointer rounded border border-zinc-700 bg-transparent"
							/>
						</div>
					</div>
				{/if}
			</div>

			<!-- Redimensionnement -->
			<div class="space-y-2.5 border-t border-zinc-800/80 pt-4">
				<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
					Redimensionnement
				</h2>
				<div class="space-y-2 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
					<label class="flex cursor-pointer items-center justify-between text-xs">
						<span class="font-medium text-zinc-200">Largeur maximale</span>
						<ToggleSwitch bind:checked={enableMaxWidth} ariaLabel="Activer la largeur maximale" />
					</label>
					{#if enableMaxWidth}
						<div class="flex items-center gap-2">
							<input
								type="number"
								min={32}
								max={8192}
								step={10}
								bind:value={maxWidth}
								class="w-full rounded-md border border-zinc-800 bg-zinc-900 px-2.5 py-1.5 font-mono text-xs text-zinc-100 focus:border-[#00D8FF] focus:outline-none"
							/>
							<span class="font-mono text-xs text-zinc-500">px</span>
						</div>
						<p class="text-[11px] text-zinc-500">
							Ratio strictement conservé · aucun agrandissement.
						</p>
					{/if}
				</div>
			</div>

			<!-- Finition Logo (optionnelle sans IA) -->
			<div class="space-y-2.5 border-t border-zinc-800/80 pt-4">
				<div class="flex items-center gap-1.5">
					<Sparkles class="h-3.5 w-3.5 text-[#00D1B2]" />
					<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
						Finition transparente
					</h2>
				</div>

				<label
					class="flex cursor-pointer items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3"
				>
					<div>
						<span class="block text-xs font-medium text-zinc-200">Auto-Trim alpha</span>
						<span class="block text-[11px] text-zinc-500">Utile sur PNG déjà détourés</span>
					</div>
					<ToggleSwitch bind:checked={autoTrim} ariaLabel="Activer Auto-Trim alpha" />
				</label>

				<div class="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
					<div class="flex items-center justify-between text-xs">
						<span class="text-zinc-200">Padding uniforme</span>
						<span class="font-mono text-[#00D1B2]">{padding} px</span>
					</div>
					<input
						type="range"
						min={0}
						max={128}
						step={2}
						bind:value={padding}
						class="w-full accent-[#00D1B2]"
					/>
				</div>
			</div>

			{#if lastExport}
				<div class="rounded-lg border border-[#00D1B2]/35 bg-[#00D1B2]/8 p-3 text-xs">
					<div class="flex items-center gap-1.5 font-medium text-[#00D1B2]">
						<CheckCircle2 class="h-3.5 w-3.5" />
						Dernier export réussi
					</div>
					<p class="mt-1 truncate font-mono text-[11px] text-zinc-300" title={lastExport.output_path}>
						{getFileName(lastExport.output_path)}
					</p>
					<p class="mt-0.5 font-mono text-[11px] text-zinc-400">
						{lastExport.width}×{lastExport.height} px · {formatBytes(lastExport.size_bytes)}
					</p>
				</div>
			{/if}
		</div>

		<!-- Boutons CTA -->
		<div class="space-y-2 border-t border-zinc-800 p-4">
			<button
				type="button"
				onclick={refreshPreview}
				disabled={!sourcePath || previewLoading || exporting}
				class="w-full rounded-lg border border-zinc-700 bg-zinc-800 px-4 py-2 text-xs font-medium text-zinc-200 transition-colors hover:border-zinc-600 hover:text-zinc-100 disabled:cursor-not-allowed disabled:border-zinc-800 disabled:bg-zinc-800 disabled:text-zinc-500"
			>
				Actualiser l’aperçu
			</button>

			<button
				type="button"
				onclick={handleExport}
				disabled={!sourcePath || exporting || previewLoading}
				class="inline-flex w-full items-center justify-center gap-2 rounded-lg bg-[#00D1B2] px-4 py-2.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-[#00E5C3] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF] disabled:cursor-not-allowed disabled:bg-zinc-800 disabled:text-zinc-500 disabled:hover:bg-zinc-800"
			>
				{#if exporting}
					<Loader2 class="h-4 w-4 animate-spin" />
					Exportation…
				{:else}
					<Save class="h-4 w-4" />
					Exporter en {exportFormat.toUpperCase()}…
				{/if}
			</button>
		</div>
	</aside>
</div>
