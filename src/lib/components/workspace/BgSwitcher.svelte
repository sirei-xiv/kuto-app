<script lang="ts">
	import type { PreviewBg } from '$lib/types';

	let {
		value = $bindable<PreviewBg>('checkerboard')
	}: {
		value: PreviewBg;
	} = $props();

	const options: { id: PreviewBg; label: string; swatchClass: string }[] = [
		{ id: 'checkerboard', label: 'Damier', swatchClass: 'bg-checkerboard border-zinc-600' },
		{ id: 'white', label: 'Blanc', swatchClass: 'bg-white border-zinc-400' },
		{ id: 'black', label: 'Noir', swatchClass: 'bg-[#09090B] border-zinc-600' }
	];
</script>

<div
	class="inline-flex items-center gap-0.5 rounded-lg border border-zinc-800 bg-zinc-900/90 p-0.5 backdrop-blur-sm"
	role="radiogroup"
	aria-label="Arrière-plan d'aperçu"
>
	{#each options as opt (opt.id)}
		{@const active = value === opt.id}
		<button
			type="button"
			role="radio"
			aria-checked={active}
			onclick={() => (value = opt.id)}
			class="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF] {active
				? 'bg-zinc-800 text-zinc-100'
				: 'text-zinc-400 hover:text-zinc-200'}"
		>
			<span class="h-3 w-3 rounded-xs border {opt.swatchClass}" aria-hidden="true"></span>
			<span>{opt.label}</span>
		</button>
	{/each}
</div>
