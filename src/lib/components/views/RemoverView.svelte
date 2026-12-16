<script lang="ts">
	import { Download, Loader2, Scissors, Upload } from 'lucide-svelte';
	import { formatBytes } from '$lib/api/tauri';
	import KutoLogo from '$lib/components/layout/KutoLogo.svelte';
	import { appState } from '$lib/stores/appState.svelte';

	let siluetaDownload = $derived(appState.downloads['silueta'] ?? null);
</script>

<div class="flex h-full min-w-0 flex-1 overflow-hidden">
	<!-- Zone centrale -->
	<section class="flex flex-1 flex-col items-center justify-center bg-zinc-950 p-8">
		{#if !appState.hasAnyModel && !appState.modelsLoading}
			<div class="w-full max-w-md rounded-2xl border border-zinc-800 bg-zinc-900 p-7 text-center">
				<div class="flex justify-center">
					<KutoLogo />
				</div>
				<p class="mt-2 font-mono text-xs text-[#00D8FF]">
					Boîte à outils locale · Zéro cloud
				</p>
				<p class="mt-4 text-sm leading-relaxed text-zinc-400">
					Téléchargez le modèle <span class="font-mono text-xs text-zinc-200">silueta.onnx</span>
					(~43 Mo) pour détourer vos logos et images 100 % hors ligne sur votre CPU.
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
					<div class="mt-6 flex flex-col gap-2">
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
							onclick={() => appState.setTab('models')}
							class="text-xs text-zinc-400 transition-colors hover:text-zinc-200"
						>
							Gérer tous les modèles IA
						</button>
					</div>
				{/if}
			</div>
		{:else}
			<div
				class="flex w-full max-w-xl flex-col items-center justify-center rounded-2xl border border-dashed border-zinc-800 bg-zinc-900/40 p-12 text-center"
			>
				<div class="flex h-12 w-12 items-center justify-center rounded-xl bg-[#00D1B2]/10 text-[#00D1B2]">
					<Upload class="h-6 w-6" />
				</div>
				<h1 class="mt-4 text-base font-semibold text-zinc-100">Détourage IA local</h1>
				<p class="mt-1.5 max-w-sm text-sm text-zinc-400">
					L’espace de travail complet (glisser-déposer natif, inférence ONNX, slider Avant/Après
					et export studio) sera activé au Jalon 2.
				</p>
				{#if appState.activeModel}
					<span
						class="mt-4 inline-flex items-center gap-1.5 rounded-full border border-[#00D1B2]/30 bg-[#00D1B2]/10 px-3 py-1 font-mono text-xs text-[#00D1B2]"
					>
						<Scissors class="h-3.5 w-3.5" />
						Modèle prêt : {appState.activeModel.id}
					</span>
				{:else if appState.modelsLoading}
					<Loader2 class="mt-4 h-4 w-4 animate-spin text-zinc-400" />
				{/if}
			</div>
		{/if}
	</section>

	<!-- Inspecteur droit (300px) -->
	<aside class="flex h-full w-[300px] shrink-0 flex-col justify-between border-l border-zinc-800 bg-zinc-900 p-4">
		<div class="space-y-4">
			<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
				Inspecteur Détourage
			</h2>
			<div class="rounded-lg border border-zinc-800 bg-zinc-950/60 p-3 text-xs text-zinc-400">
				Sélectionnez ou déposez une image (<span class="font-mono text-zinc-300">PNG, JPG, WebP</span>)
				pour configurer le détourage, l’Auto-Trim et le Padding logo.
			</div>
		</div>

		<button
			type="button"
			disabled
			class="w-full rounded-lg bg-[#00D1B2] px-4 py-2.5 text-sm font-medium text-zinc-950 opacity-40"
		>
			Traiter l’image
		</button>
	</aside>
</div>
