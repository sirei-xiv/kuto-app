<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import Sidebar from '$lib/components/layout/Sidebar.svelte';
	import ToastContainer from '$lib/components/layout/ToastContainer.svelte';
	import BatchView from '$lib/components/views/BatchView.svelte';
	import ModelsView from '$lib/components/views/ModelsView.svelte';
	import OptimizerView from '$lib/components/views/OptimizerView.svelte';
	import RemoverView from '$lib/components/views/RemoverView.svelte';
	import { appState } from '$lib/stores/appState.svelte';

	onMount(() => {
		void appState.init();
	});

	onDestroy(() => {
		appState.destroy();
	});
</script>

<div class="flex h-screen w-screen overflow-hidden bg-zinc-950 text-zinc-100">
	<Sidebar />

	<main class="flex h-full min-w-0 flex-1 overflow-hidden">
		{#if appState.activeTab === 'remover'}
			<RemoverView />
		{:else if appState.activeTab === 'optimizer'}
			<OptimizerView />
		{:else if appState.activeTab === 'batch'}
			<BatchView />
		{:else}
			<ModelsView />
		{/if}
	</main>

	<ToastContainer />
</div>
