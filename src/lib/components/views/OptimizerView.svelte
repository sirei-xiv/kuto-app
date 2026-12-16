<script lang="ts">
	import { SlidersHorizontal } from 'lucide-svelte';
</script>

<div class="flex h-full min-w-0 flex-1 overflow-hidden">
	<section class="flex flex-1 flex-col items-center justify-center bg-zinc-950 p-8">
		<div
			class="flex w-full max-w-xl flex-col items-center justify-center rounded-2xl border border-dashed border-zinc-800 bg-zinc-900/40 p-12 text-center"
		>
			<div class="flex h-12 w-12 items-center justify-center rounded-xl bg-[#00D8FF]/10 text-[#00D8FF]">
				<SlidersHorizontal class="h-6 w-6" />
			</div>
			<h1 class="mt-4 text-base font-semibold text-zinc-100">Optimiseur &amp; Conversion</h1>
			<p class="mt-1.5 max-w-sm text-sm text-zinc-400">
				Conversion rapide PNG / WebP / JPG, redimensionnement intelligent et compression locale
				(activé au Jalon 3).
			</p>
		</div>
	</section>

	<aside class="flex h-full w-[300px] shrink-0 flex-col justify-between border-l border-zinc-800 bg-zinc-900 p-4">
		<div class="space-y-4">
			<h2 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
				Export &amp; Compression
			</h2>
			<div class="rounded-lg border border-zinc-800 bg-zinc-950/60 p-3 text-xs text-zinc-400">
				Formats supportés : <span class="font-mono text-zinc-300">PNG · WebP · JPG</span>.
			</div>
		</div>

		<button
			type="button"
			disabled
			class="w-full rounded-lg bg-[#00D1B2] px-4 py-2.5 text-sm font-medium text-zinc-950 opacity-40"
		>
			Exporter
		</button>
	</aside>
</div>
