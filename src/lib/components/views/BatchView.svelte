<script lang="ts">
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import {
		AlertTriangle,
		CheckCircle2,
		FolderInput,
		FolderOpen,
		FolderOutput,
		ImagePlus,
		Loader2,
		Play,
		Square,
		Trash2,
		X,
		XCircle
	} from 'lucide-svelte';
	import { onDestroy, onMount } from 'svelte';
	import {
		cancelBatch,
		formatError,
		formatSignedBytes,
		getFileName,
		getParentDirLabel,
		isSupportedImagePath,
		isTauriRuntime,
		onBatchProgress,
		openOutputFolder,
		pickDirectory,
		pickMultipleImageFiles,
		runBatch,
		scanImageFolder
	} from '$lib/api/tauri';
	import ToggleSwitch from '$lib/components/ui/ToggleSwitch.svelte';
	import Dropzone from '$lib/components/workspace/Dropzone.svelte';
	import { appState } from '$lib/stores/appState.svelte';
	import type { BatchSummary, OutputFormat, RemovalMode } from '$lib/types';

	type QueueStatus = 'pending' | 'success' | 'error';

	interface QueueItem {
		path: string;
		status: QueueStatus;
		error: string | null;
		savedBytes: number;
	}

	// File d'attente & progression
	let queue = $state<QueueItem[]>([]);
	let running = $state(false);
	let cancelling = $state(false);
	let completedCount = $state(0);
	let summary = $state<BatchSummary | null>(null);
	let isWindowDragging = $state(false);
	let recursiveFolderScan = $state(false);

	// Pipeline Batch
	let removeBackground = $state<boolean>(true);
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
	let autoTrim = $state<boolean>(false);
	let alphaThreshold = $state<number>(10);
	let padding = $state<number>(0);
	let format = $state<OutputFormat>('png');
	let quality = $state<number>(90);
	let jpgBackgroundHex = $state<string>('#FFFFFF');
	let enableMaxWidth = $state<boolean>(false);
	let maxWidth = $state<number>(1200);
	let outputDir = $state<string>('');
	let suffix = $state<string>('_clean');

	const solidBgPresets = [
		{ label: 'Blanc', hex: '#FFFFFF' },
		{ label: 'Noir', hex: '#09090B' }
	];

	function handleSolidColorInput(event: Event): void {
		const value = (event.currentTarget as HTMLInputElement).value.toUpperCase();
		solidCustomHex = value;
		solidBgColor = value;
	}

	$effect(() => {
		const installed = appState.installedModels;
		if (installed.length > 0 && !installed.some((m) => m.id === selectedModelId)) {
			selectedModelId = appState.activeModel?.id ?? installed[0]!.id;
		}
	});

	let progressPercent = $derived(
		queue.length > 0 ? Math.min(100, (completedCount / queue.length) * 100) : 0
	);

	let needsAiModel = $derived(removeBackground && removalMode === 'ai');

	let canStartBatch = $derived(
		!running &&
			queue.length > 0 &&
			outputDir.trim().length > 0 &&
			(!needsAiModel || appState.hasAnyModel)
	);

	let unlistenBatch: (() => void) | null = null;
	let unlistenDrop: (() => void) | null = null;

	onMount(() => {
		if (!isTauriRuntime()) return;

		void onBatchProgress((evt) => {
			completedCount = evt.index;
			queue = queue.map((item) =>
				item.path === evt.current_file
					? {
							...item,
							status: evt.success ? 'success' : 'error',
							error: evt.error,
							savedBytes: evt.saved_bytes
						}
					: item
			);
		}).then((fn) => {
			unlistenBatch = fn;
		});

		void getCurrentWebview()
			.onDragDropEvent((event) => {
				if (queue.length === 0 || running) return;
				const type = event.payload.type;
				if (type === 'enter' || type === 'over') {
					isWindowDragging = true;
				} else if (type === 'leave') {
					isWindowDragging = false;
				} else if (type === 'drop') {
					isWindowDragging = false;
					addPaths(event.payload.paths);
				}
			})
			.then((fn) => {
				unlistenDrop = fn;
			});
	});

	onDestroy(() => {
		if (unlistenBatch) {
			unlistenBatch();
			unlistenBatch = null;
		}
		if (unlistenDrop) {
			unlistenDrop();
			unlistenDrop = null;
		}
	});

	function addPaths(paths: string[]): void {
		const valid = paths.filter((p) => isSupportedImagePath(p));
		if (valid.length === 0) {
			appState.addToast(
				'error',
				'Aucune image valide trouvée',
				'Formats pris en charge : PNG, JPG, JPEG, WebP.'
			);
			return;
		}

		const existing = new Set(queue.map((item) => item.path));
		const additions: QueueItem[] = [];
		for (const p of valid) {
			if (!existing.has(p)) {
				existing.add(p);
				additions.push({ path: p, status: 'pending', error: null, savedBytes: 0 });
			}
		}

		if (additions.length > 0) {
			queue = [...queue, ...additions];
			summary = null;
		}
	}

	async function handleAddFiles(): Promise<void> {
		if (running) return;
		const files = await pickMultipleImageFiles();
		if (files.length > 0) {
			addPaths(files);
		}
	}

	async function handleAddFolder(): Promise<void> {
		if (running) return;
		const dir = await pickDirectory('Sélectionner un dossier d’images');
		if (!dir) return;

		try {
			const scanned = await scanImageFolder(dir, recursiveFolderScan);
			if (scanned.length === 0) {
				appState.addToast(
					'info',
					'Dossier vide',
					'Aucune image PNG, JPG ou WebP trouvée dans ce dossier.'
				);
				return;
			}
			addPaths(scanned);
			appState.addToast(
				'info',
				`${scanned.length} image${scanned.length > 1 ? 's' : ''} détectée${scanned.length > 1 ? 's' : ''}`
			);
		} catch (err) {
			appState.addToast('error', 'Impossible de scanner le dossier', formatError(err));
		}
	}

	async function handleChooseOutputDir(): Promise<void> {
		if (running) return;
		const dir = await pickDirectory('Choisir le dossier de sortie');
		if (dir) {
			outputDir = dir;
		}
	}

	function removeQueueItem(path: string): void {
		if (running) return;
		queue = queue.filter((item) => item.path !== path);
		if (queue.length === 0) {
			summary = null;
			completedCount = 0;
		}
	}

	function clearQueue(): void {
		if (running) return;
		queue = [];
		summary = null;
		completedCount = 0;
	}

	async function handleRunBatch(): Promise<void> {
		if (!canStartBatch) return;

		running = true;
		cancelling = false;
		completedCount = 0;
		summary = null;
		queue = queue.map((item) => ({
			...item,
			status: 'pending',
			error: null,
			savedBytes: 0
		}));

		try {
			const result = await runBatch({
				input_paths: queue.map((q) => q.path),
				output_dir: outputDir,
				suffix,
				remove_background: removeBackground,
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
				format,
				quality,
				background_hex: jpgBackgroundHex,
				max_width: enableMaxWidth && maxWidth > 0 ? Math.round(maxWidth) : null
			});

			summary = result;

			if (result.cancelled) {
				appState.addToast(
					'info',
					'Lot annulé',
					`${result.processed} fichier(s) traité(s) avant l’arrêt.`
				);
			} else if (result.failed > 0) {
				appState.addToast(
					'error',
					'Lot terminé avec des erreurs',
					`${result.processed} réussi(s), ${result.failed} en erreur.`
				);
			} else {
				appState.addToast(
					'success',
					'Lot terminé',
					`${result.processed} image(s) exportée(s) · ${formatSignedBytes(result.total_saved_bytes)}`
				);
			}
		} catch (err) {
			appState.addToast('error', 'Impossible de lancer le lot', formatError(err), 6500);
		} finally {
			running = false;
			cancelling = false;
		}
	}

	async function handleCancelBatch(): Promise<void> {
		if (!running || cancelling) return;
		cancelling = true;
		try {
			await cancelBatch();
		} catch (err) {
			appState.addToast('error', 'Erreur lors de l’annulation', formatError(err));
		}
	}

	async function handleOpenOutputFolder(): Promise<void> {
		if (!outputDir) return;
		try {
			await openOutputFolder(outputDir);
		} catch (err) {
			appState.addToast('error', 'Impossible d’ouvrir le dossier', formatError(err));
		}
	}
</script>

<div class="flex h-full min-w-0 flex-1 overflow-hidden">
	<!-- Zone centrale -->
	<section class="relative flex min-w-0 flex-1 flex-col overflow-hidden bg-zinc-950">
		<!-- Barre d'actions supérieure -->
		<div
			class="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800/80 bg-zinc-950 px-4 py-2.5"
		>
			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					onclick={handleAddFiles}
					disabled={running}
					class="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-200 transition-colors hover:border-zinc-700 hover:text-zinc-100 disabled:opacity-40"
				>
					<ImagePlus class="h-3.5 w-3.5 text-[#00D1B2]" />
					Ajouter des images
				</button>

				<button
					type="button"
					onclick={handleAddFolder}
					disabled={running}
					class="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-200 transition-colors hover:border-zinc-700 hover:text-zinc-100 disabled:opacity-40"
				>
					<FolderInput class="h-3.5 w-3.5 text-[#00D8FF]" />
					Ajouter un dossier
				</button>

				<label
					class="inline-flex cursor-pointer items-center gap-2 rounded-lg border border-zinc-800/80 bg-zinc-900/50 px-2.5 py-1.5 text-[11px] text-zinc-400 select-none"
				>
					<ToggleSwitch
						bind:checked={recursiveFolderScan}
						disabled={running}
						ariaLabel="Inclure les sous-dossiers"
					/>
					Sous-dossiers (récursif)
				</label>
			</div>

			<div class="flex items-center gap-3">
				{#if queue.length > 0}
					<span class="font-mono text-xs text-zinc-400">
						{queue.length} fichier{queue.length > 1 ? 's' : ''}
					</span>
					<button
						type="button"
						onclick={clearQueue}
						disabled={running}
						class="inline-flex items-center gap-1 rounded-lg border border-zinc-800 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-400 transition-colors hover:border-rose-500/40 hover:text-rose-400 disabled:opacity-40"
					>
						<Trash2 class="h-3.5 w-3.5" />
						Vider
					</button>
				{/if}
			</div>
		</div>

		{#if queue.length === 0}
			<div class="flex flex-1 items-center justify-center p-8">
				<Dropzone
					title="Déposez plusieurs images pour le mode Batch"
					subtitle="Appliquez le même pipeline (détourage IA, Auto-Trim, Padding, conversion WebP/PNG/JPG) à toute une série hors ligne."
					buttonLabel="Sélectionner des images"
					multiple={true}
					onFilesSelected={addPaths}
					onPickCustom={handleAddFiles}
				/>
			</div>
		{:else}
			<div class="flex min-h-0 flex-1 flex-col overflow-hidden p-4">
				<!-- Barre de progression / Bilan -->
				{#if running || summary}
					<div class="mb-4 rounded-xl border border-zinc-800 bg-zinc-900 p-4">
						<div class="flex flex-wrap items-center justify-between gap-3">
							<div class="flex items-center gap-2">
								{#if running}
									<Loader2 class="h-4 w-4 animate-spin text-[#00D8FF]" />
									<span class="text-xs font-medium text-zinc-100">
										{cancelling
											? 'Arrêt en cours après le fichier actif…'
											: `Traitement en cours (${completedCount} / ${queue.length})`}
									</span>
								{:else if summary?.cancelled}
									<AlertTriangle class="h-4 w-4 text-amber-400" />
									<span class="text-xs font-medium text-amber-300">
										Lot interrompu ({summary.processed} traité{summary.processed > 1 ? 's' : ''})
									</span>
								{:else if summary && summary.failed > 0}
									<AlertTriangle class="h-4 w-4 text-rose-400" />
									<span class="text-xs font-medium text-zinc-100">
										Terminé : {summary.processed} OK · {summary.failed} erreur{summary.failed > 1 ? 's' : ''}
									</span>
								{:else if summary}
									<CheckCircle2 class="h-4 w-4 text-[#00D1B2]" />
									<span class="text-xs font-medium text-[#00D1B2]">
										Lot terminé · {summary.processed} image{summary.processed > 1 ? 's' : ''} traitée{summary.processed > 1 ? 's' : ''}
									</span>
								{/if}
							</div>

							<div class="flex items-center gap-3">
								{#if summary}
									<span class="font-mono text-xs text-zinc-400">
										Delta poids : {formatSignedBytes(summary.total_saved_bytes)}
									</span>
									{#if outputDir}
										<button
											type="button"
											onclick={handleOpenOutputFolder}
											class="inline-flex items-center gap-1.5 rounded-lg bg-[#00D1B2] px-3 py-1.5 text-xs font-medium text-zinc-950 transition-colors hover:bg-[#00E5C3]"
										>
											<FolderOpen class="h-3.5 w-3.5" />
											Ouvrir le dossier de sortie
										</button>
									{/if}
								{:else}
									<span class="font-mono text-xs text-[#00D8FF]">
										{progressPercent.toFixed(0)} %
									</span>
								{/if}
							</div>
						</div>

						<div class="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
							<div
								class="h-full rounded-full bg-gradient-to-r from-[#00D1B2] to-[#00D8FF] transition-all duration-150"
								style="width: {running ? Math.max(2, progressPercent) : progressPercent}%"
							></div>
						</div>
					</div>
				{/if}

				<!-- Liste des fichiers -->
				<div class="flex-1 overflow-y-auto rounded-xl border border-zinc-800 bg-zinc-900/50">
					<ul class="divide-y divide-zinc-800/70">
						{#each queue as item, idx (item.path)}
							<li class="flex items-center justify-between gap-3 px-4 py-2.5 text-xs">
								<div class="flex min-w-0 items-center gap-3">
									<span class="w-6 shrink-0 text-right font-mono text-[11px] text-zinc-500">
										{idx + 1}
									</span>
									<div class="min-w-0">
										<p class="truncate font-medium text-zinc-200" title={item.path}>
											{getFileName(item.path)}
										</p>
										<p class="truncate font-mono text-[10px] text-zinc-500" title={item.path}>
											{getParentDirLabel(item.path)}
										</p>
										{#if item.error}
											<p class="mt-0.5 text-[11px] text-rose-400">{item.error}</p>
										{/if}
									</div>
								</div>

								<div class="flex shrink-0 items-center gap-2.5">
									{#if item.status === 'success'}
										<span class="font-mono text-[11px] text-zinc-400">
											{formatSignedBytes(item.savedBytes)}
										</span>
										<span
											class="inline-flex items-center gap-1 rounded-full bg-[#00D1B2]/12 px-2 py-0.5 font-mono text-[11px] text-[#00D1B2]"
										>
											<CheckCircle2 class="h-3 w-3" />
											OK
										</span>
									{:else if item.status === 'error'}
										<span
											class="inline-flex items-center gap-1 rounded-full bg-rose-500/12 px-2 py-0.5 font-mono text-[11px] text-rose-400"
										>
											<XCircle class="h-3 w-3" />
											Erreur
										</span>
									{:else}
										<span
											class="rounded-full bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-400"
										>
											En attente
										</span>
									{/if}

									{#if !running}
										<button
											type="button"
											onclick={() => removeQueueItem(item.path)}
											class="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
											aria-label="Retirer de la file"
										>
											<X class="h-3.5 w-3.5" />
										</button>
									{/if}
								</div>
							</li>
						{/each}
					</ul>
				</div>
			</div>
		{/if}

		{#if isWindowDragging}
			<div
				class="pointer-events-none absolute inset-4 z-30 flex items-center justify-center rounded-2xl border-2 border-dashed border-[#00D8FF] bg-zinc-950/80 backdrop-blur-xs"
			>
				<p class="text-sm font-medium text-[#00D8FF]">
					Relâchez pour ajouter ces images à la file Batch
				</p>
			</div>
		{/if}
	</section>

	<!-- Inspecteur droit (300px) -->
	<aside class="flex h-full w-[300px] shrink-0 flex-col border-l border-zinc-800 bg-zinc-900">
		<div class="flex-1 space-y-5 overflow-y-auto p-4">
			<!-- Détourage (activable/désactivable) -->
			<div class="space-y-3">
				<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
					Détourage
				</h2>

				<label
					class="flex cursor-pointer items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3"
				>
					<div>
						<span class="block text-xs font-medium text-zinc-200">Supprimer l’arrière-plan</span>
						<span class="block text-[11px] text-zinc-500">
							Désactivez pour compression seule
						</span>
					</div>
					<ToggleSwitch
						bind:checked={removeBackground}
						disabled={running}
						ariaLabel="Activer la suppression d'arrière-plan"
					/>
				</label>

				{#if removeBackground}
					<!-- Onglet segmenté IA / Fond uni -->
					<div
						role="tablist"
						aria-label="Mode de détourage Batch"
						class="grid grid-cols-2 gap-1 rounded-xl border border-zinc-800 bg-zinc-950 p-1"
					>
						<button
							type="button"
							role="tab"
							disabled={running}
							aria-selected={removalMode === 'ai'}
							onclick={() => (removalMode = 'ai')}
							class="flex flex-col items-center justify-center gap-0.5 rounded-lg px-2 py-1.5 text-center transition-colors disabled:opacity-50 {removalMode ===
							'ai'
								? 'bg-zinc-800 text-zinc-100 ring-1 ring-[#00D1B2]/50'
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
							disabled={running}
							aria-selected={removalMode === 'solid_bg'}
							onclick={() => (removalMode = 'solid_bg')}
							class="flex flex-col items-center justify-center gap-0.5 rounded-lg px-2 py-1.5 text-center transition-colors disabled:opacity-50 {removalMode ===
							'solid_bg'
								? 'bg-zinc-800 text-zinc-100 ring-1 ring-[#00D1B2]/50'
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

					{#if removalMode === 'ai'}
						{#if appState.hasAnyModel}
							<div class="space-y-1.5">
								<select
									bind:value={selectedModelId}
									disabled={running}
									class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-xs text-zinc-100 focus:border-[#00D8FF] focus:outline-none disabled:opacity-50"
								>
									{#each appState.models as model (model.id)}
										<option value={model.id} disabled={!model.installed}>
											{model.name} ({model.input_size}px){model.installed ? '' : ' — non installé'}
										</option>
									{/each}
								</select>
								<p class="text-[11px] leading-relaxed text-zinc-500">
									<span class="text-zinc-300">isnet-general-use</span> offre une précision supérieure
									sur les contours fins.
								</p>
							</div>
						{:else}
							<div class="rounded-lg border border-amber-500/30 bg-amber-500/8 p-3 text-xs text-amber-300">
								Aucun modèle IA installé.
								<button
									type="button"
									onclick={() => appState.setTab('models')}
									class="mt-1 block font-medium text-[#00D8FF] underline"
								>
									Télécharger Silueta (43 Mo)
								</button>
							</div>
						{/if}

						<!-- Affinage des bords (IA) -->
						<div class="space-y-2.5 rounded-lg border border-zinc-800/80 bg-zinc-950/40 p-2.5">
							<p class="text-[11px] font-semibold tracking-wider text-zinc-400 uppercase">
								Affinage des bords
							</p>

							<label class="flex cursor-pointer items-center justify-between gap-2 text-xs">
								<span class="font-medium text-zinc-200">Anti-halo</span>
								<ToggleSwitch
									bind:checked={decontaminateEdges}
									disabled={running}
									ariaLabel="Activer l'anti-halo Batch"
								/>
							</label>

							<div class="space-y-1">
								<div class="flex items-center justify-between text-xs">
									<span class="text-zinc-300">Netteté</span>
									<span class="font-mono text-[#00D1B2]">{maskSharpness} %</span>
								</div>
								<input
									type="range"
									min={0}
									max={100}
									step={1}
									bind:value={maskSharpness}
									disabled={running}
									class="w-full accent-[#00D1B2]"
								/>
							</div>

							<div class="space-y-1">
								<div class="flex items-center justify-between text-xs">
									<span class="text-zinc-300">Érosion</span>
									<span class="font-mono text-[#00D8FF]">{edgeErode} px</span>
								</div>
								<input
									type="range"
									min={0}
									max={3}
									step={1}
									bind:value={edgeErode}
									disabled={running}
									class="w-full accent-[#00D1B2]"
								/>
							</div>
						</div>
					{:else}
						<!-- Réglages Fond uni / Logo -->
						<div class="space-y-2.5 rounded-lg border border-zinc-800/80 bg-zinc-950/40 p-2.5">
							<div class="space-y-2">
								<div class="flex items-center justify-between text-xs">
									<span class="font-medium text-zinc-200">Couleur de fond</span>
									<span class="font-mono text-[11px] text-[#00D8FF]">
										{solidBgColor ?? 'Auto'}
									</span>
								</div>
								<div class="flex items-center gap-2">
									<button
										type="button"
										disabled={running}
										onclick={() => (solidBgColor = null)}
										class="rounded-md border px-2 py-1 text-[11px] font-medium transition-colors disabled:opacity-50 {solidBgColor ===
										null
											? 'border-[#00D1B2] bg-[#00D1B2]/15 text-[#00D1B2]'
											: 'border-zinc-700 bg-zinc-900 text-zinc-400 hover:text-zinc-200'}"
									>
										Auto (coins)
									</button>
									{#each solidBgPresets as preset (preset.hex)}
										<button
											type="button"
											disabled={running}
											onclick={() => {
												solidBgColor = preset.hex;
												solidCustomHex = preset.hex;
											}}
											title={preset.label}
											aria-label={`Fond ${preset.label}`}
											class="h-6 w-6 rounded-md border transition-transform hover:scale-105 disabled:opacity-50 {solidBgColor?.toUpperCase() ===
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
										disabled={running}
										aria-label="Couleur de fond Batch personnalisée"
										class="h-6 w-8 cursor-pointer rounded border border-zinc-700 bg-transparent disabled:opacity-50"
									/>
								</div>
							</div>

							<div class="space-y-1">
								<div class="flex items-center justify-between text-xs">
									<span class="text-zinc-300">Tolérance</span>
									<span class="font-mono text-[#00D1B2]">{tolerance}</span>
								</div>
								<input
									type="range"
									min={0}
									max={100}
									step={1}
									bind:value={tolerance}
									disabled={running}
									class="w-full accent-[#00D1B2]"
								/>
							</div>

							<div class="space-y-1">
								<div class="flex items-center justify-between text-xs">
									<span class="text-zinc-300">Douceur des bords</span>
									<span class="font-mono text-[#00D8FF]">{smoothness}</span>
								</div>
								<input
									type="range"
									min={0}
									max={50}
									step={1}
									bind:value={smoothness}
									disabled={running}
									class="w-full accent-[#00D1B2]"
								/>
							</div>

							<label class="flex cursor-pointer items-center justify-between gap-2 text-xs">
								<span class="font-medium text-zinc-200">Vider les trous internes</span>
								<ToggleSwitch
									bind:checked={removeInnerHoles}
									disabled={running}
									ariaLabel="Vider les trous internes Batch"
								/>
							</label>

							<label class="flex cursor-pointer items-center justify-between gap-2 text-xs">
								<span class="font-medium text-zinc-200">Anti-halo</span>
								<ToggleSwitch
									bind:checked={decontaminateEdges}
									disabled={running}
									ariaLabel="Activer l'anti-halo Batch"
								/>
							</label>
						</div>
					{/if}
				{/if}
			</div>

			<!-- Finition Logo -->
			<div class="space-y-2.5 border-t border-zinc-800/80 pt-4">
				<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
					Finition Logo
				</h2>

				<label
					class="flex cursor-pointer items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/60 p-3 text-xs"
				>
					<span class="font-medium text-zinc-200">Auto-Trim (alpha &gt; {alphaThreshold})</span>
					<ToggleSwitch
						bind:checked={autoTrim}
						disabled={running}
						ariaLabel="Activer Auto-Trim Batch"
					/>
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
						disabled={running}
						class="w-full accent-[#00D1B2]"
					/>
				</div>
			</div>

			<!-- Export & Taille -->
			<div class="space-y-3 border-t border-zinc-800/80 pt-4">
				<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
					Format &amp; Taille
				</h2>

				<div class="grid grid-cols-3 gap-1 rounded-lg border border-zinc-800 bg-zinc-950 p-1">
					{#each ['png', 'webp', 'jpg'] as fmt (fmt)}
						<button
							type="button"
							disabled={running}
							onclick={() => (format = fmt as OutputFormat)}
							class="rounded-md py-1.5 font-mono text-xs uppercase transition-colors {format === fmt
								? 'bg-[#00D1B2] font-semibold text-zinc-950'
								: 'text-zinc-400 hover:text-zinc-200'}"
						>
							{fmt}
						</button>
					{/each}
				</div>

				{#if format !== 'png'}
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
							disabled={running}
							class="w-full accent-[#00D1B2]"
						/>
					</div>
				{/if}

				{#if format === 'jpg'}
					<div class="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/60 p-3 text-xs">
						<span class="text-zinc-300">Fond JPG</span>
						<div class="flex items-center gap-2">
							<span class="font-mono text-[11px] text-zinc-400">{jpgBackgroundHex}</span>
							<input
								type="color"
								bind:value={jpgBackgroundHex}
								disabled={running}
								aria-label="Couleur de fond JPEG batch"
								class="h-6 w-8 cursor-pointer rounded border border-zinc-700 bg-transparent"
							/>
						</div>
					</div>
				{/if}

				<div class="space-y-2 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
					<label class="flex cursor-pointer items-center justify-between text-xs">
						<span class="font-medium text-zinc-200">Largeur max</span>
						<ToggleSwitch
							bind:checked={enableMaxWidth}
							disabled={running}
							ariaLabel="Activer la largeur max Batch"
						/>
					</label>
					{#if enableMaxWidth}
						<div class="flex items-center gap-2">
							<input
								type="number"
								min={32}
								max={8192}
								step={10}
								bind:value={maxWidth}
								disabled={running}
								class="w-full rounded-md border border-zinc-800 bg-zinc-900 px-2.5 py-1.5 font-mono text-xs text-zinc-100 focus:border-[#00D8FF] focus:outline-none"
							/>
							<span class="font-mono text-xs text-zinc-500">px</span>
						</div>
					{/if}
				</div>
			</div>

			<!-- Destination -->
			<div class="space-y-2.5 border-t border-zinc-800/80 pt-4">
				<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
					Destination
				</h2>

				<button
					type="button"
					onclick={handleChooseOutputDir}
					disabled={running}
					class="flex w-full items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-left text-xs transition-colors hover:border-zinc-700 disabled:opacity-50"
				>
					<FolderOutput class="h-4 w-4 shrink-0 text-[#00D1B2]" />
					<span class="truncate font-mono text-[11px] {outputDir ? 'text-zinc-200' : 'text-zinc-500'}">
						{outputDir || 'Choisir le dossier de sortie…'}
					</span>
				</button>

				<div class="space-y-1">
					<label for="batch-suffix" class="block text-[11px] text-zinc-400">
						Suffixe de fichier (ex. logo{suffix}.{format})
					</label>
					<input
						id="batch-suffix"
						type="text"
						bind:value={suffix}
						disabled={running}
						placeholder="_clean"
						class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 font-mono text-xs text-zinc-100 focus:border-[#00D8FF] focus:outline-none disabled:opacity-50"
					/>
				</div>
			</div>
		</div>

		<!-- Bouton CTA / Annuler -->
		<div class="border-t border-zinc-800 p-4">
			{#if running}
				<button
					type="button"
					onclick={handleCancelBatch}
					disabled={cancelling}
					class="inline-flex w-full items-center justify-center gap-2 rounded-lg bg-rose-500 px-4 py-2.5 text-sm font-medium text-white transition-colors hover:bg-rose-400 disabled:opacity-60"
				>
					<Square class="h-4 w-4 fill-current" />
					{cancelling ? 'Annulation…' : 'Annuler le lot'}
				</button>
			{:else}
				<button
					type="button"
					onclick={handleRunBatch}
					disabled={!canStartBatch}
					class="inline-flex w-full items-center justify-center gap-2 rounded-lg bg-[#00D1B2] px-4 py-2.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-[#00E5C3] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF] disabled:cursor-not-allowed disabled:bg-zinc-800 disabled:text-zinc-500 disabled:hover:bg-zinc-800"
				>
					<Play class="h-4 w-4 fill-current" />
					Lancer le lot ({queue.length})
				</button>
			{/if}
		</div>
	</aside>
</div>
