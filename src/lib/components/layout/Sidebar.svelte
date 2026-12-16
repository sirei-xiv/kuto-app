<script lang="ts">
	import { Cpu, Layers, Scissors, SlidersHorizontal } from 'lucide-svelte';
	import { appState } from '$lib/stores/appState.svelte';
	import type { AppTab } from '$lib/types';
	import KutoLogo from './KutoLogo.svelte';

	interface NavItem {
		id: AppTab;
		label: string;
		icon: typeof Scissors;
	}

	const navItems: NavItem[] = [
		{ id: 'remover', label: 'Détourage', icon: Scissors },
		{ id: 'optimizer', label: 'Optimiseur', icon: SlidersHorizontal },
		{ id: 'batch', label: 'Batch', icon: Layers },
		{ id: 'models', label: 'Modèles', icon: Cpu }
	];
</script>

<aside
	class="flex h-full w-[220px] shrink-0 flex-col justify-between border-r border-zinc-800 bg-zinc-900 select-none"
>
	<div>
		<div class="flex h-16 items-center border-b border-zinc-800/80 px-4">
			<KutoLogo />
		</div>

		<nav class="flex flex-col gap-1 p-3" aria-label="Navigation principale">
			{#each navItems as item (item.id)}
				{@const Icon = item.icon}
				{@const active = appState.activeTab === item.id}
				<button
					type="button"
					onclick={() => appState.setTab(item.id)}
					class="group relative flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF] {active
						? 'bg-[#00D1B2]/12 text-[#00D1B2]'
						: 'text-zinc-400 hover:bg-zinc-800/70 hover:text-zinc-100'}"
				>
					{#if active}
						<span
							class="absolute top-1.5 bottom-1.5 left-0 w-0.5 rounded-r bg-[#00D1B2]"
							aria-hidden="true"
						></span>
					{/if}
					<Icon class="h-4 w-4 shrink-0" />
					<span class="flex-1 text-left">{item.label}</span>

					{#if item.id === 'models' && !appState.hasAnyModel && !appState.modelsLoading}
						<span
							class="h-2 w-2 rounded-full bg-amber-400"
							title="Aucun modèle IA installé"
						></span>
					{/if}
				</button>
			{/each}
		</nav>
	</div>

	<div class="border-t border-zinc-800/80 p-3">
		<button
			type="button"
			onclick={() => appState.setTab('models')}
			class="w-full rounded-lg border border-zinc-800 bg-zinc-950/70 p-2.5 text-left transition-colors hover:border-zinc-700 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF]"
		>
			{#if appState.activeModel}
				<div class="flex items-center gap-2">
					<span class="h-2 w-2 shrink-0 rounded-full bg-[#00D1B2]"></span>
					<span class="text-xs font-medium text-zinc-200">Hors ligne prêt</span>
				</div>
				<div class="mt-1 flex items-center justify-between gap-2 pl-4">
					<span class="truncate font-mono text-[11px] text-zinc-400">
						{appState.activeModel.id}
					</span>
					<span class="font-mono text-[10px] text-zinc-500">
						{appState.activeModel.input_size}px
					</span>
				</div>
			{:else if appState.isAnyDownloading}
				<div class="flex items-center gap-2">
					<span class="h-2 w-2 shrink-0 animate-pulse rounded-full bg-[#00D8FF]"></span>
					<span class="text-xs font-medium text-[#00D8FF]">Téléchargement…</span>
				</div>
				<p class="mt-1 pl-4 text-[11px] text-zinc-500">Préparation locale</p>
			{:else}
				<div class="flex items-center gap-2">
					<span class="h-2 w-2 shrink-0 rounded-full bg-amber-400"></span>
					<span class="text-xs font-medium text-amber-300">Modèle requis</span>
				</div>
				<p class="mt-1 pl-4 text-[11px] text-zinc-500">Installer Silueta (43 Mo)</p>
			{/if}
		</button>

		<p class="mt-3 px-1 text-center text-[11px] text-zinc-500">
			Boîte à outils locale · Zéro cloud
		</p>
	</div>
</aside>
