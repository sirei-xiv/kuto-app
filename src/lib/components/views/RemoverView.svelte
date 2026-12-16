<script lang="ts">
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import {
		Columns2,
		Download,
		Eye,
		FolderOpen,
		Loader2,
		Maximize2,
		RotateCcw,
		Save,
		Scissors,
		SlidersHorizontal,
		Sparkles,
		Zap,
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
	import KutoLogo from '$lib/components/layout/KutoLogo.svelte';
	import ToggleSwitch from '$lib/components/ui/ToggleSwitch.svelte';
	import BgSwitcher from '$lib/components/workspace/BgSwitcher.svelte';
	import CompareSlider from '$lib/components/workspace/CompareSlider.svelte';
	import Dropzone from '$lib/components/workspace/Dropzone.svelte';
	import { appState } from '$lib/stores/appState.svelte';
	import type { OutputFormat, PreviewBg, ProcessImageResult, RemovalMode } from '$lib/types';

	// Fichier & résultats
	let sourcePath = $state<string | null>(null);
	let result = $state<ProcessImageResult | null>(null);
	let processing = $state(false);
	let exporting = $state(false);
	let isWindowDragging = $state(false);

	// Aperçu
	let previewBg = $state<PreviewBg>('checkerboard');
	let zoom = $state<number>(1);
	let viewMode = $state<'compare' | 'result'>('compare');

	// Paramètres Détourage (IA & Fond uni / Logo)
	let removalMode = $state<RemovalMode>('ai');
	let selectedModelId = $state<string>(appState.activeModel?.id ?? 'silueta');
	let maskSharpness = $state<number>(35);
	let edgeErode = $state<number>(0);
	let solidBgColor = $state<string | null>(null);
	let solidCustomHex = $state<string>('#FFFFFF');
	let tolerance = $state<number>(22);
	let smoothness = $state<number>(12);
	let removeInnerHoles = $state<boolean>(true);
	let decontaminateEdges = $state<boolean>(true);

	// Finition Logo
	let autoTrim = $state<boolean>(false);
	let alphaThreshold = $state<number>(10);
	let padding = $state<number>(0);

	// Paramètres Export Studio
	let exportFormat = $state<OutputFormat>('png');
	let exportQuality = $state<number>(90);
	let jpgBackgroundHex = $state<string>('#FFFFFF');
	let enableMaxWidth = $state<boolean>(false);
	let maxWidth = $state<number>(1200);

	// Synchroniser le modèle sélectionné si les modèles changent
	$effect(() => {
		const installed = appState.installedModels;
		if (installed.length > 0 && !installed.some((m) => m.id === selectedModelId)) {
			selectedModelId = appState.activeModel?.id ?? installed[0]!.id;
		}
	});

	let siluetaDownload = $derived(appState.downloads['silueta'] ?? null);
	let beforeSrc = $derived(sourcePath ? toAssetUrl(sourcePath) : null);
	let afterSrc = $derived(result ? toAssetUrl(result.preview_path) : null);
	let fileName = $derived(sourcePath ? getFileName(sourcePath) : '');
	let requiresAiModel = $derived(removalMode === 'ai');
	let canProcess = $derived(
		Boolean(sourcePath) && !processing && (!requiresAiModel || appState.hasAnyModel)
	);
	let showModelOnboarding = $derived(
		requiresAiModel && !appState.hasAnyModel && !appState.modelsLoading && !sourcePath
	);

	let unlistenDrop: (() => void) | null = null;

	onMount(() => {
		if (!isTauriRuntime()) return;

		void getCurrentWebview()
			.onDragDropEvent((event) => {
				if (!sourcePath) return; // Géré par <Dropzone> quand aucune image n'est chargée
				const type = event.payload.type;
				if (type === 'enter' || type === 'over') {
					isWindowDragging = true;
				} else if (type === 'leave') {
					isWindowDragging = false;
				} else if (type === 'drop') {
					isWindowDragging = false;
					const valid = event.payload.paths.find((p) => isSupportedImagePath(p));
					if (valid) {
						loadSourceImage(valid);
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

	function loadSourceImage(path: string): void {
		sourcePath = path;
		result = null;
		zoom = 1;
		viewMode = 'compare';
	}

	async function handlePickAnother(): Promise<void> {
		const chosen = await pickImageFile();
		if (chosen) {
			loadSourceImage(chosen);
		}
	}

	function handleReset(): void {
		sourcePath = null;
		result = null;
		zoom = 1;
		viewMode = 'compare';
	}

	async function handleProcess(): Promise<void> {
		if (!sourcePath || processing) return;

		if (removalMode === 'ai' && !appState.hasAnyModel) {
			appState.addToast(
				'error',
				'Aucun modèle IA installé',
				'Téléchargez un modèle dans l’onglet Modèles ou basculez en mode Fond uni / Logo.'
			);
			appState.setTab('models');
			return;
		}

		processing = true;
		try {
			const processed = await processSingleImage({
				input_path: sourcePath,
				remove_background: true,
				removal_mode: removalMode,
				model_id: selectedModelId,
				mask_sharpness: maskSharpness,
				edge_erode: edgeErode,
				bg_color: solidBgColor,
				tolerance,
				smoothness,
				remove_inner_holes: removeInnerHoles,
				decontaminate_edges: decontaminateEdges,
				auto_trim: autoTrim,
				alpha_threshold: alphaThreshold,
				padding,
				max_width: enableMaxWidth && maxWidth > 0 ? Math.round(maxWidth) : null
			});
			result = processed;
			appState.addToast(
				'success',
				'Détourage terminé',
				`${processed.width}×${processed.height} px · ${processed.duration_ms} ms`
			);
		} catch (err) {
			appState.addToast('error', 'Échec du détourage', formatError(err), 6000);
		} finally {
			processing = false;
		}
	}

	async function handleExport(): Promise<void> {
		if (!sourcePath || !result || exporting) return;

		const defaultName = buildSuggestedExportName(sourcePath, '_kuto', exportFormat);
		const destPath = await pickSaveImagePath(defaultName, exportFormat);
		if (!destPath) return; // Annulé proprement par l'utilisateur

		exporting = true;
		try {
			const exported = await exportImage({
				source_path: result.preview_path,
				output_path: destPath,
				format: exportFormat,
				quality: exportQuality,
				background_hex: jpgBackgroundHex,
				max_width: enableMaxWidth && maxWidth > 0 ? Math.round(maxWidth) : null
			});

			appState.addToast(
				'success',
				'Image exportée',
				`${getFileName(exported.output_path)} (${formatBytes(exported.size_bytes)})`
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

	const solidBgPresets = [
		{ label: 'Blanc', hex: '#FFFFFF' },
		{ label: 'Noir', hex: '#09090B' }
	];

	function handleSolidColorInput(event: Event): void {
		const value = (event.currentTarget as HTMLInputElement).value.toUpperCase();
		solidCustomHex = value;
		solidBgColor = value;
	}
</script>

<div class="flex h-full min-w-0 flex-1 overflow-hidden">
	<!-- Zone centrale -->
	<section class="relative flex min-w-0 flex-1 flex-col overflow-hidden bg-zinc-950">
		{#if showModelOnboarding}
			<div class="flex flex-1 items-center justify-center p-8">
				<div class="w-full max-w-md rounded-2xl border border-zinc-800 bg-zinc-900 p-7 text-center">
					<div class="flex justify-center">
						<KutoLogo />
					</div>
					<p class="mt-2 font-mono text-xs text-[#00D8FF]">
						Boîte à outils locale · Zéro cloud
					</p>
					<p class="mt-4 text-sm leading-relaxed text-zinc-400">
						Installez le modèle <span class="font-mono text-xs text-zinc-200">silueta.onnx</span>
						(~43 Mo) une seule fois pour détourer vos photos 100 % hors ligne sur votre CPU.
					</p>

					{#if siluetaDownload}
						<div class="mt-5 space-y-1.5 text-left">
							<div class="flex items-center justify-between font-mono text-xs text-zinc-400">
								<span>
									{formatBytes(siluetaDownload.downloaded_bytes)} / {formatBytes(
										siluetaDownload.total_bytes
									)}
								</span>
								<span class="text-[#00D8FF]">{siluetaDownload.percent.toFixed(1)} %</span>
							</div>
							<div class="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
								<div
									class="h-full rounded-full bg-gradient-to-r from-[#00D1B2] to-[#00D8FF] transition-all duration-150"
									style="width: {Math.min(100, Math.max(2, siluetaDownload.percent))}%"
								></div>
							</div>
						</div>
					{:else}
						<div class="mt-6 flex flex-col gap-2.5">
							<button
								type="button"
								onclick={() => appState.startDownload('silueta')}
								class="inline-flex w-full items-center justify-center gap-2 rounded-lg bg-[#00D1B2] px-4 py-2.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-[#00E5C3] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF]"
							>
								<Download class="h-4 w-4" />
								Télécharger Silueta (43 Mo)
							</button>
							<button
								type="button"
								onclick={() => (removalMode = 'solid_bg')}
								class="inline-flex w-full items-center justify-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800/80 px-4 py-2 text-xs font-medium text-zinc-200 transition-colors hover:border-[#00D1B2]/60 hover:text-zinc-100"
							>
								<Zap class="h-3.5 w-3.5 text-[#00D1B2]" />
								Utiliser le mode Fond uni / Logo (sans modèle)
							</button>
							<button
								type="button"
								onclick={() => appState.setTab('models')}
								class="text-xs text-zinc-400 transition-colors hover:text-zinc-200"
							>
								Choisir un autre modèle (ISNet Haute précision)
							</button>
						</div>
					{/if}
				</div>
			</div>
		{:else if !sourcePath || !beforeSrc}
			<div class="flex flex-1 items-center justify-center p-8">
				<Dropzone
					title="Déposez une image à détourer"
					subtitle={removalMode === 'solid_bg'
						? 'Glissez un logo ou une icône sur fond uni ici. Détourage Rust instantané et sans halo.'
						: 'Glissez un logo, un produit ou une photo ici. Traitement 100 % local sur votre machine.'}
					buttonLabel="Ouvrir une image"
					onFilesSelected={(paths) => {
						if (paths[0]) loadSourceImage(paths[0]);
					}}
				/>
			</div>
		{:else}
			<!-- Barre d'outils flottante supérieure -->
			<div
				class="z-20 flex items-center justify-between gap-3 border-b border-zinc-800/80 bg-zinc-950/90 px-4 py-2.5 backdrop-blur-sm"
			>
				<div class="flex items-center gap-2">
					<BgSwitcher bind:value={previewBg} />

					{#if afterSrc}
						<div
							class="inline-flex items-center gap-0.5 rounded-lg border border-zinc-800 bg-zinc-900 p-0.5"
						>
							<button
								type="button"
								onclick={() => (viewMode = 'compare')}
								class="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-xs font-medium transition-colors {viewMode ===
								'compare'
									? 'bg-zinc-800 text-[#00D1B2]'
									: 'text-zinc-400 hover:text-zinc-200'}"
							>
								<Columns2 class="h-3.5 w-3.5" />
								Avant / Après
							</button>
							<button
								type="button"
								onclick={() => (viewMode = 'result')}
								class="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-xs font-medium transition-colors {viewMode ===
								'result'
									? 'bg-zinc-800 text-[#00D1B2]'
									: 'text-zinc-400 hover:text-zinc-200'}"
							>
								<Eye class="h-3.5 w-3.5" />
								Résultat
							</button>
						</div>
					{/if}
				</div>

				<div class="flex items-center gap-1.5">
					<div
						class="inline-flex items-center rounded-lg border border-zinc-800 bg-zinc-900 p-0.5"
					>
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
							title="Réinitialiser le zoom"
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
							title="Ajuster à la fenêtre"
							aria-label="Ajuster à la fenêtre"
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
						title="Réinitialiser l'espace de travail"
						aria-label="Réinitialiser"
					>
						<RotateCcw class="h-3.5 w-3.5" />
					</button>
				</div>
			</div>

			<!-- Canvas principal -->
			<div class="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden">
				<CompareSlider
					{beforeSrc}
					{afterSrc}
					bg={previewBg}
					{zoom}
					mode={viewMode}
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

				{#if processing}
					<div
						class="absolute inset-0 z-30 flex flex-col items-center justify-center gap-3 bg-zinc-950/75 backdrop-blur-xs"
					>
						<div class="flex items-center gap-2.5 rounded-xl border border-zinc-800 bg-zinc-900 px-5 py-3.5 shadow-2xl">
							<Loader2 class="h-5 w-5 animate-spin text-[#00D1B2]" />
							<div class="text-left">
								<p class="text-sm font-medium text-zinc-100">
									{removalMode === 'solid_bg'
										? 'Détourage fond uni en cours…'
										: 'Détourage IA en cours…'}
								</p>
								<p class="font-mono text-[11px] text-zinc-400">
									{removalMode === 'solid_bg'
										? 'Moteur Rust natif · Anti-halo'
										: `Modèle ${selectedModelId} · CPU local`}
								</p>
							</div>
						</div>
					</div>
				{/if}
			</div>

			<!-- Barre de métadonnées inférieure -->
			<div
				class="flex flex-wrap items-center justify-between gap-2 border-t border-zinc-800/80 bg-zinc-950 px-4 py-2 font-mono text-xs text-zinc-400"
			>
				<span class="truncate text-zinc-300" title={sourcePath}>{fileName}</span>

				{#if result}
					<div class="flex flex-wrap items-center gap-x-4 gap-y-1">
						<span>
							{result.original_width}×{result.original_height}
							{#if result.width !== result.original_width || result.height !== result.original_height}
								→ <span class="text-[#00D1B2]">{result.width}×{result.height} px</span>
							{:else}
								px
							{/if}
						</span>
						<span>
							{formatBytes(result.original_bytes)} →
							<span class="text-zinc-200">{formatBytes(result.estimated_bytes)}</span>
						</span>
						<span class="text-[#00D8FF]">{result.duration_ms} ms</span>
					</div>
				{:else}
					<span class="text-zinc-500">Prêt · Cliquez sur « Détourer »</span>
				{/if}
			</div>
		{/if}
	</section>

	<!-- Inspecteur droit (300px) -->
	<aside
		class="flex h-full w-[300px] shrink-0 flex-col border-l border-zinc-800 bg-zinc-900"
	>
		<div class="flex-1 space-y-5 overflow-y-auto p-4">
			<!-- Sélecteur de mode de détourage -->
			<div class="space-y-2">
				<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
					Mode de détourage
				</h2>

				<div
					role="tablist"
					aria-label="Mode de détourage"
					class="grid grid-cols-2 gap-1 rounded-xl border border-zinc-800 bg-zinc-950 p-1"
				>
					<button
						type="button"
						role="tab"
						aria-selected={removalMode === 'ai'}
						onclick={() => (removalMode = 'ai')}
						class="flex flex-col items-center justify-center gap-0.5 rounded-lg px-2 py-2 text-center transition-colors {removalMode ===
						'ai'
							? 'bg-zinc-800 text-zinc-100 shadow-xs ring-1 ring-[#00D1B2]/50'
							: 'text-zinc-400 hover:text-zinc-200'}"
					>
						<span class="text-xs font-medium">IA (Photos)</span>
						<span class="text-[10px] {removalMode === 'ai' ? 'text-[#00D8FF]' : 'text-zinc-500'}">
							ONNX local
						</span>
					</button>

					<button
						type="button"
						role="tab"
						aria-selected={removalMode === 'solid_bg'}
						onclick={() => (removalMode = 'solid_bg')}
						class="flex flex-col items-center justify-center gap-0.5 rounded-lg px-2 py-2 text-center transition-colors {removalMode ===
						'solid_bg'
							? 'bg-zinc-800 text-zinc-100 shadow-xs ring-1 ring-[#00D1B2]/50'
							: 'text-zinc-400 hover:text-zinc-200'}"
					>
						<span class="text-xs font-medium">Fond uni / Logo</span>
						<span
							class="rounded-full px-1.5 py-px font-mono text-[9px] font-medium uppercase {removalMode ===
							'solid_bg'
								? 'bg-[#00D1B2]/18 text-[#00D1B2]'
								: 'bg-zinc-900 text-zinc-500'}"
						>
							Instantané
						</span>
					</button>
				</div>

				<p class="text-[11px] leading-relaxed text-zinc-500">
					{#if removalMode === 'ai'}
						Pour portraits, objets et fonds complexes.
					{:else}
						Pour logos, icônes et graphismes sur fond uni (sans modèle IA).
					{/if}
				</p>
			</div>

			{#if removalMode === 'ai'}
				<!-- Modèle IA -->
				<div class="space-y-2 border-t border-zinc-800/80 pt-4">
					<div class="flex items-center justify-between">
						<label
							for="remover-model"
							class="text-xs font-semibold tracking-wider text-zinc-400 uppercase"
						>
							Modèle IA
						</label>
						<button
							type="button"
							onclick={() => appState.setTab('models')}
							class="text-[11px] text-[#00D8FF] hover:underline"
						>
							Gérer
						</button>
					</div>

					{#if appState.hasAnyModel}
						<select
							id="remover-model"
							bind:value={selectedModelId}
							class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-xs text-zinc-100 focus:border-[#00D8FF] focus:outline-none"
						>
							{#each appState.models as model (model.id)}
								<option value={model.id} disabled={!model.installed}>
									{model.name} ({model.input_size}px){model.installed ? '' : ' — non installé'}
								</option>
							{/each}
						</select>
						<p class="text-[11px] leading-relaxed text-zinc-500">
							<span class="text-zinc-300">isnet-general-use</span> (1024 px) offre une précision
							bien supérieure pour les détails fins.
						</p>
					{:else}
						<div class="rounded-lg border border-amber-500/30 bg-amber-500/8 p-3 text-xs text-amber-300">
							Aucun modèle ONNX installé.
							<button
								type="button"
								onclick={() => appState.setTab('models')}
								class="mt-1 block font-medium text-[#00D8FF] hover:underline"
							>
								Installer un modèle dans Modèles →
							</button>
						</div>
					{/if}
				</div>

				<!-- Affinage des bords (IA) -->
				<div class="space-y-3 border-t border-zinc-800/80 pt-4">
					<div class="flex items-center gap-1.5">
						<SlidersHorizontal class="h-3.5 w-3.5 text-[#00D8FF]" />
						<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
							Affinage des bords
						</h2>
					</div>

					<label
						class="flex cursor-pointer items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3"
					>
						<div>
							<span class="block text-xs font-medium text-zinc-200">Anti-halo</span>
							<span class="block text-[11px] text-zinc-500">
								Décontamine les couleurs de bordure
							</span>
						</div>
						<ToggleSwitch
							bind:checked={decontaminateEdges}
							ariaLabel="Activer la décontamination anti-halo"
						/>
					</label>

					<div class="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="font-medium text-zinc-200">Netteté</span>
							<span class="font-mono text-[#00D1B2]">{maskSharpness} %</span>
						</div>
						<input
							type="range"
							min={0}
							max={100}
							step={1}
							bind:value={maskSharpness}
							class="w-full accent-[#00D1B2]"
						/>
						<div class="flex justify-between font-mono text-[10px] text-zinc-500">
							<span>Doux</span>
							<span>35 %</span>
							<span>Net</span>
						</div>
					</div>

					<div class="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="font-medium text-zinc-200">Érosion</span>
							<span class="font-mono text-[#00D8FF]">{edgeErode} px</span>
						</div>
						<input
							type="range"
							min={0}
							max={3}
							step={1}
							bind:value={edgeErode}
							class="w-full accent-[#00D1B2]"
						/>
						<div class="flex justify-between font-mono text-[10px] text-zinc-500">
							<span>0 px</span>
							<span>1 px</span>
							<span>2 px</span>
							<span>3 px</span>
						</div>
					</div>
				</div>
			{:else}
				<!-- Options Fond uni / Logo -->
				<div class="space-y-3 border-t border-zinc-800/80 pt-4">
					<div class="flex items-center gap-1.5">
						<Zap class="h-3.5 w-3.5 text-[#00D1B2]" />
						<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
							Réglages Fond uni
						</h2>
					</div>

					<!-- Sélecteur couleur de fond -->
					<div class="space-y-2.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="font-medium text-zinc-200">Couleur de fond</span>
							<span class="font-mono text-[11px] text-[#00D8FF]">
								{solidBgColor ?? 'Auto'}
							</span>
						</div>

						<div class="flex items-center gap-2">
							<button
								type="button"
								onclick={() => (solidBgColor = null)}
								class="rounded-md border px-2.5 py-1 text-[11px] font-medium transition-colors {solidBgColor ===
								null
									? 'border-[#00D1B2] bg-[#00D1B2]/15 text-[#00D1B2]'
									: 'border-zinc-700 bg-zinc-900 text-zinc-400 hover:text-zinc-200'}"
							>
								Auto (coins)
							</button>

							{#each solidBgPresets as preset (preset.hex)}
								<button
									type="button"
									onclick={() => {
										solidBgColor = preset.hex;
										solidCustomHex = preset.hex;
									}}
									title={preset.label}
									aria-label={`Fond ${preset.label}`}
									class="h-6 w-6 rounded-md border transition-transform hover:scale-105 {solidBgColor?.toUpperCase() ===
									preset.hex
										? 'border-[#00D1B2] ring-2 ring-[#00D1B2]/40'
										: 'border-zinc-700'}"
									style="background-color: {preset.hex};"
								></button>
							{/each}

							<input
								type="color"
								value={solidBgColor ?? solidCustomHex}
								oninput={handleSolidColorInput}
								aria-label="Couleur de fond personnalisée"
								title="Couleur personnalisée"
								class="h-6 w-8 cursor-pointer rounded border border-zinc-700 bg-transparent"
							/>
						</div>
					</div>

					<!-- Tolérance -->
					<div class="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="font-medium text-zinc-200">Tolérance</span>
							<span class="font-mono text-[#00D1B2]">{tolerance}</span>
						</div>
						<input
							type="range"
							min={0}
							max={100}
							step={1}
							bind:value={tolerance}
							class="w-full accent-[#00D1B2]"
						/>
						<div class="flex justify-between font-mono text-[10px] text-zinc-500">
							<span>0</span>
							<span>22</span>
							<span>100</span>
						</div>
					</div>

					<!-- Douceur des bords -->
					<div class="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="font-medium text-zinc-200">Douceur des bords</span>
							<span class="font-mono text-[#00D8FF]">{smoothness}</span>
						</div>
						<input
							type="range"
							min={0}
							max={50}
							step={1}
							bind:value={smoothness}
							class="w-full accent-[#00D1B2]"
						/>
						<div class="flex justify-between font-mono text-[10px] text-zinc-500">
							<span>Net (0)</span>
							<span>12</span>
							<span>50</span>
						</div>
					</div>

					<!-- Vider les trous internes -->
					<label
						class="flex cursor-pointer items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3"
					>
						<div>
							<span class="block text-xs font-medium text-zinc-200">Vider les trous internes</span>
							<span class="block text-[11px] text-zinc-500">
								Nettoie l’intérieur des lettres (o, a, e…)
							</span>
						</div>
						<ToggleSwitch
							bind:checked={removeInnerHoles}
							ariaLabel="Vider les trous internes"
						/>
					</label>

					<!-- Anti-halo -->
					<label
						class="flex cursor-pointer items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3"
					>
						<div>
							<span class="block text-xs font-medium text-zinc-200">Anti-halo</span>
							<span class="block text-[11px] text-zinc-500">
								Retire la teinte du fond sur les contours
							</span>
						</div>
						<ToggleSwitch
							bind:checked={decontaminateEdges}
							ariaLabel="Activer la décontamination anti-halo"
						/>
					</label>
				</div>
			{/if}

			<!-- Finition Logo -->
			<div class="space-y-3 border-t border-zinc-800/80 pt-4">
				<div class="flex items-center gap-1.5">
					<Sparkles class="h-3.5 w-3.5 text-[#00D1B2]" />
					<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
						Finition Logo
					</h2>
				</div>

				<!-- Interrupteur Auto-Trim -->
				<label
					class="flex cursor-pointer items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3"
				>
					<div>
						<span class="block text-xs font-medium text-zinc-200">Auto-Trim</span>
						<span class="block text-[11px] text-zinc-500">
							Rogne le vide transparent
						</span>
					</div>
					<ToggleSwitch bind:checked={autoTrim} ariaLabel="Activer Auto-Trim" />
				</label>

				{#if autoTrim}
					<div class="space-y-1.5 px-1">
						<div class="flex items-center justify-between text-xs">
							<span class="text-zinc-400">Seuil alpha</span>
							<span class="font-mono text-zinc-200">&gt; {alphaThreshold}</span>
						</div>
						<input
							type="range"
							min={1}
							max={100}
							step={1}
							bind:value={alphaThreshold}
							class="w-full accent-[#00D1B2]"
						/>
					</div>
				{/if}

				<!-- Padding uniforme -->
				<div class="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
					<div class="flex items-center justify-between text-xs">
						<span class="font-medium text-zinc-200">Padding uniforme</span>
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
					<div class="flex justify-between font-mono text-[10px] text-zinc-500">
						<span>0 px</span>
						<span>64 px</span>
						<span>128 px</span>
					</div>
				</div>
			</div>

			<!-- Export Studio -->
			<div class="space-y-3 border-t border-zinc-800/80 pt-4">
				<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
					Export Studio
				</h2>

				<!-- Format -->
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

				<!-- Qualité (WebP & JPG) -->
				{#if exportFormat !== 'png'}
					<div class="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="text-zinc-300">Qualité</span>
							<span class="font-mono text-[#00D8FF]">{exportQuality} %</span>
						</div>
						<input
							type="range"
							min={1}
							max={100}
							step={1}
							bind:value={exportQuality}
							class="w-full accent-[#00D1B2]"
						/>
					</div>
				{/if}

				<!-- Couleur de fond (JPG uniquement) -->
				{#if exportFormat === 'jpg'}
					<div class="space-y-2 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
						<div class="flex items-center justify-between text-xs">
							<span class="text-zinc-300">Fond de remplacement</span>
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
								aria-label="Couleur personnalisée du fond JPG"
								class="h-6 w-8 cursor-pointer rounded border border-zinc-700 bg-transparent"
							/>
						</div>
					</div>
				{/if}

				<!-- Largeur maximale optionnelle -->
				<div class="space-y-2 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
					<label class="flex cursor-pointer items-center justify-between text-xs">
						<span class="font-medium text-zinc-200">Limiter la largeur</span>
						<ToggleSwitch bind:checked={enableMaxWidth} ariaLabel="Limiter la largeur" />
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
							Ne jamais agrandir une image déjà plus petite.
						</p>
					{/if}
				</div>
			</div>
		</div>

		<!-- Boutons CTA fixés en bas -->
		<div class="space-y-2 border-t border-zinc-800 p-4">
			<button
				type="button"
				onclick={handleProcess}
				disabled={!canProcess}
				class="inline-flex w-full items-center justify-center gap-2 rounded-lg bg-[#00D1B2] px-4 py-2.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-[#00E5C3] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF] disabled:cursor-not-allowed disabled:bg-zinc-800 disabled:text-zinc-500 disabled:hover:bg-zinc-800"
			>
				{#if processing}
					<Loader2 class="h-4 w-4 animate-spin" />
					Traitement…
				{:else}
					<Scissors class="h-4 w-4" />
					{result ? 'Retraiter l’image' : 'Détourer l’image'}
				{/if}
			</button>

			<button
				type="button"
				onclick={handleExport}
				disabled={!result || processing || exporting}
				class="inline-flex w-full items-center justify-center gap-2 rounded-lg border border-zinc-700 bg-zinc-800 px-4 py-2 text-xs font-medium text-zinc-100 transition-colors hover:border-[#00D1B2]/60 hover:bg-zinc-800/80 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF] disabled:cursor-not-allowed disabled:border-zinc-800 disabled:bg-zinc-800 disabled:text-zinc-500"
			>
				{#if exporting}
					<Loader2 class="h-3.5 w-3.5 animate-spin" />
					Enregistrement…
				{:else}
					<Save
						class="h-3.5 w-3.5 {!result || processing || exporting ? 'text-zinc-500' : 'text-[#00D1B2]'}"
					/>
					Exporter en {exportFormat.toUpperCase()}…
				{/if}
			</button>
		</div>
	</aside>
</div>
