<script lang="ts">
	import {
		Check,
		Cpu,
		Download,
		HardDrive,
		Loader2,
		RefreshCw,
		ShieldCheck,
		Sparkles,
		Trash2
	} from 'lucide-svelte';
	import { formatBytes } from '$lib/api/tauri';
	import KutoLogo from '$lib/components/layout/KutoLogo.svelte';
	import { appState } from '$lib/stores/appState.svelte';

	let confirmDeleteId = $state<string | null>(null);
	let deletingId = $state<string | null>(null);

	let totalInstalledMb = $derived(
		appState.installedModels.reduce((acc, item) => acc + item.size_mb, 0)
	);

	let siluetaDownload = $derived(appState.downloads['silueta'] ?? null);

	async function handleDelete(modelId: string): Promise<void> {
		deletingId = modelId;
		try {
			await appState.removeModel(modelId);
			confirmDeleteId = null;
		} finally {
			deletingId = null;
		}
	}
</script>

<div class="flex h-full min-w-0 flex-1 overflow-hidden">
	<!-- Zone centrale -->
	<section class="flex-1 overflow-y-auto bg-zinc-950 p-6">
		<div class="mx-auto max-w-3xl space-y-6">
			<header class="flex items-start justify-between gap-4">
				<div>
					<h1 class="text-xl font-semibold tracking-tight text-zinc-100">
						Modèles IA &amp; Paramètres
					</h1>
					<p class="mt-1 text-sm text-zinc-400">
						Téléchargez les modèles ONNX une seule fois. Tous les traitements s’exécutent ensuite
						100 % hors ligne sur votre CPU.
					</p>
				</div>

				<button
					type="button"
					onclick={() => appState.refreshModels()}
					disabled={appState.modelsLoading}
					class="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-300 transition-colors hover:border-zinc-700 hover:text-zinc-100 disabled:opacity-50"
				>
					<RefreshCw class="h-3.5 w-3.5 {appState.modelsLoading ? 'animate-spin' : ''}" />
					Actualiser
				</button>
			</header>

			<!-- Bandeau premier lancement si aucun modèle n'est présent -->
			{#if !appState.hasAnyModel && !appState.modelsLoading}
				<div
					class="rounded-xl border border-[#00D1B2]/30 bg-gradient-to-br from-zinc-900 via-zinc-900 to-[#00D1B2]/5 p-5"
				>
					<div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
						<div class="space-y-2">
							<KutoLogo />
							<p class="font-mono text-xs text-[#00D8FF]">
								Boîte à outils locale · Zéro cloud
							</p>
							<p class="max-w-lg text-sm text-zinc-300">
								Aucun modèle IA n’est encore installé sur cet ordinateur. Téléchargez
								<span class="font-mono text-xs text-zinc-100">silueta.onnx</span> (~43 Mo)
								pour activer le détourage hors ligne en quelques secondes.
							</p>
						</div>

						<button
							type="button"
							onclick={() => appState.startDownload('silueta')}
							disabled={Boolean(siluetaDownload)}
							class="inline-flex shrink-0 items-center justify-center gap-2 rounded-lg bg-[#00D1B2] px-4 py-2.5 text-sm font-medium text-zinc-950 transition-colors hover:bg-[#00E5C3] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF] disabled:opacity-60"
						>
							{#if siluetaDownload}
								<Loader2 class="h-4 w-4 animate-spin" />
								Téléchargement…
							{:else}
								<Download class="h-4 w-4" />
								Installer Silueta (43 Mo)
							{/if}
						</button>
					</div>

					{#if siluetaDownload}
						<div class="mt-4 space-y-1.5">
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
					{/if}
				</div>
			{/if}

			<!-- Liste des modèles ONNX -->
			<div class="space-y-3">
				{#each appState.models as model (model.id)}
					{@const download = appState.downloads[model.id] ?? null}
					{@const isActive = appState.activeModel?.id === model.id}
					<article
						class="rounded-xl border bg-zinc-900 p-5 transition-colors {isActive
							? 'border-[#00D1B2]/50'
							: 'border-zinc-800'}"
					>
						<div class="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
							<div class="min-w-0 space-y-2">
								<div class="flex flex-wrap items-center gap-2">
									<h2 class="text-base font-semibold text-zinc-100">{model.name}</h2>

									{#if model.recommended}
										<span
											class="inline-flex items-center gap-1 rounded-full bg-[#00D8FF]/12 px-2 py-0.5 text-[11px] font-medium text-[#00D8FF]"
										>
											<Sparkles class="h-3 w-3" />
											Recommandé
										</span>
									{/if}

									{#if model.installed}
										<span
											class="inline-flex items-center gap-1 rounded-full bg-[#00D1B2]/12 px-2 py-0.5 text-[11px] font-medium text-[#00D1B2]"
										>
											<Check class="h-3 w-3" />
											Installé · Hors ligne
										</span>
									{:else}
										<span
											class="inline-flex items-center rounded-full bg-zinc-800 px-2 py-0.5 text-[11px] font-medium text-zinc-400"
										>
											Non installé
										</span>
									{/if}
								</div>

								<p class="text-sm text-zinc-400">{model.description}</p>

								<div class="flex flex-wrap items-center gap-x-4 gap-y-1 font-mono text-xs text-zinc-500">
									<span>ID : {model.id}</span>
									<span>Tenseur : {model.input_size}×{model.input_size}</span>
									<span>Poids : ~{model.size_mb.toFixed(1)} Mo</span>
								</div>

								{#if model.file_path}
									<p class="truncate font-mono text-[11px] text-zinc-500" title={model.file_path}>
										{model.file_path}
									</p>
								{/if}
							</div>

							<div class="flex shrink-0 items-center gap-2">
								{#if model.installed}
									{#if isActive}
										<span
											class="inline-flex items-center gap-1.5 rounded-lg border border-[#00D1B2]/40 bg-[#00D1B2]/10 px-3 py-1.5 text-xs font-medium text-[#00D1B2]"
										>
											<Check class="h-3.5 w-3.5" />
											Actif
										</span>
									{:else}
										<button
											type="button"
											onclick={() => appState.setActiveModel(model.id)}
											class="rounded-lg border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-200 transition-colors hover:border-[#00D1B2]/60 hover:text-zinc-100"
										>
											Utiliser
										</button>
									{/if}

									{#if confirmDeleteId === model.id}
										<button
											type="button"
											onclick={() => handleDelete(model.id)}
											disabled={deletingId === model.id}
											class="inline-flex items-center gap-1.5 rounded-lg bg-rose-500 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-rose-400 disabled:opacity-50"
										>
											{#if deletingId === model.id}
												<Loader2 class="h-3.5 w-3.5 animate-spin" />
											{/if}
											Confirmer
										</button>
										<button
											type="button"
											onclick={() => (confirmDeleteId = null)}
											class="rounded-lg border border-zinc-700 px-2.5 py-1.5 text-xs text-zinc-400 hover:text-zinc-200"
										>
											Annuler
										</button>
									{:else}
										<button
											type="button"
											onclick={() => (confirmDeleteId = model.id)}
											class="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 px-2.5 py-1.5 text-xs text-zinc-400 transition-colors hover:border-rose-500/40 hover:text-rose-400"
											title="Supprimer le fichier local pour libérer de l'espace"
										>
											<Trash2 class="h-3.5 w-3.5" />
											Supprimer
										</button>
									{/if}
								{:else}
									<button
										type="button"
										onclick={() => appState.startDownload(model.id)}
										disabled={Boolean(download)}
										class="inline-flex items-center gap-1.5 rounded-lg bg-[#00D1B2] px-3.5 py-2 text-xs font-medium text-zinc-950 transition-colors hover:bg-[#00E5C3] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF] disabled:opacity-60"
									>
										{#if download}
											<Loader2 class="h-3.5 w-3.5 animate-spin" />
											Téléchargement…
										{:else}
											<Download class="h-3.5 w-3.5" />
											Télécharger ({model.size_mb.toFixed(0)} Mo)
										{/if}
									</button>
								{/if}
							</div>
						</div>

						{#if download}
							<div class="mt-4 space-y-1.5 border-t border-zinc-800/80 pt-3">
								<div class="flex items-center justify-between font-mono text-xs text-zinc-400">
									<span>
										{formatBytes(download.downloaded_bytes)} / {formatBytes(download.total_bytes)}
									</span>
									<span class="text-[#00D8FF]">{download.percent.toFixed(1)} %</span>
								</div>
								<div class="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
									<div
										class="h-full rounded-full bg-gradient-to-r from-[#00D1B2] to-[#00D8FF] transition-all duration-150"
										style="width: {Math.min(100, Math.max(2, download.percent))}%"
									></div>
								</div>
							</div>
						{/if}
					</article>
				{/each}
			</div>
		</div>
	</section>

	<!-- Inspecteur droit (300px) -->
	<aside class="flex h-full w-[300px] shrink-0 flex-col justify-between border-l border-zinc-800 bg-zinc-900 p-4">
		<div class="space-y-5">
			<div>
				<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
					État local
				</h2>
				<div class="mt-3 space-y-2.5 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
					<div class="flex items-center justify-between text-xs">
						<span class="flex items-center gap-1.5 text-zinc-400">
							<Cpu class="h-3.5 w-3.5 text-[#00D8FF]" />
							Modèles prêts
						</span>
						<span class="font-mono text-zinc-100">
							{appState.installedModels.length} / {appState.models.length}
						</span>
					</div>
					<div class="flex items-center justify-between text-xs">
						<span class="flex items-center gap-1.5 text-zinc-400">
							<HardDrive class="h-3.5 w-3.5 text-[#00D1B2]" />
							Espace disque
						</span>
						<span class="font-mono text-zinc-100">
							{totalInstalledMb.toFixed(1)} Mo
						</span>
					</div>
				</div>
			</div>

			<div class="rounded-lg border border-zinc-800 bg-zinc-950/60 p-3.5">
				<div class="flex items-center gap-2 text-xs font-medium text-zinc-200">
					<ShieldCheck class="h-4 w-4 text-[#00D1B2]" />
					Confidentialité garantie
				</div>
				<p class="mt-2 text-xs leading-relaxed text-zinc-400">
					Vos images ne quittent jamais votre machine. Les téléchargements passent par un
					fichier temporaire <code class="font-mono text-[11px] text-zinc-300">.onnx.part</code>
					puis sont validés atomiquement.
				</p>
			</div>

			<div class="rounded-lg border border-zinc-800 bg-zinc-950/60 p-3.5">
				<p class="text-xs font-medium text-zinc-200">Moteur d’exécution</p>
				<p class="mt-1 font-mono text-[11px] text-zinc-400">
					ONNX Runtime (CPU local)
				</p>
				<p class="mt-1 text-xs text-zinc-500">
					Session mise en cache en mémoire vive pour enchaîner les détourages instantanément.
				</p>
			</div>
		</div>

		<div class="border-t border-zinc-800 pt-3 font-mono text-[11px] text-zinc-500">
			Kuto v0.1.0 · Katorz Lab
		</div>
	</aside>
</div>
