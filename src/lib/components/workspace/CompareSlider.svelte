<script lang="ts">
	import { MoveHorizontal } from 'lucide-svelte';
	import type { PreviewBg } from '$lib/types';

	let {
		beforeSrc,
		afterSrc = null,
		bg = 'checkerboard',
		zoom = 1,
		mode = 'compare'
	}: {
		beforeSrc: string;
		afterSrc?: string | null;
		bg?: PreviewBg;
		zoom?: number;
		mode?: 'compare' | 'result';
	} = $props();

	let splitPercent = $state(50);
	let dragging = $state(false);
	let stageEl = $state<HTMLDivElement | null>(null);

	let bgClass = $derived(
		bg === 'white'
			? 'bg-white'
			: bg === 'black'
				? 'bg-[#09090B]'
				: 'bg-checkerboard'
	);

	function updateSplitFromClientX(clientX: number): void {
		if (!stageEl) return;
		const rect = stageEl.getBoundingClientRect();
		if (rect.width <= 0) return;
		const raw = ((clientX - rect.left) / rect.width) * 100;
		splitPercent = Math.min(100, Math.max(0, raw));
	}

	function handlePointerDown(event: PointerEvent): void {
		if (!afterSrc || mode !== 'compare') return;
		dragging = true;
		(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
		updateSplitFromClientX(event.clientX);
	}

	function handlePointerMove(event: PointerEvent): void {
		if (!dragging) return;
		updateSplitFromClientX(event.clientX);
	}

	function handlePointerUp(event: PointerEvent): void {
		if (!dragging) return;
		dragging = false;
		const target = event.currentTarget as HTMLElement;
		if (target.hasPointerCapture(event.pointerId)) {
			target.releasePointerCapture(event.pointerId);
		}
	}

	function handleKeyDown(event: KeyboardEvent): void {
		if (!afterSrc || mode !== 'compare') return;
		const step = event.shiftKey ? 10 : 2;
		if (event.key === 'ArrowLeft') {
			event.preventDefault();
			splitPercent = Math.max(0, splitPercent - step);
		} else if (event.key === 'ArrowRight') {
			event.preventDefault();
			splitPercent = Math.min(100, splitPercent + step);
		} else if (event.key === 'Home') {
			event.preventDefault();
			splitPercent = 0;
		} else if (event.key === 'End') {
			event.preventDefault();
			splitPercent = 100;
		}
	}
</script>

<div class="relative flex h-full w-full items-center justify-center overflow-auto p-6">
	<div
		bind:this={stageEl}
		role="group"
		aria-label="Aperçu interactif"
		class="relative flex max-h-full max-w-full items-center justify-center overflow-hidden rounded-xl border border-zinc-800 shadow-2xl select-none {bgClass} {afterSrc &&
		mode === 'compare'
			? 'cursor-ew-resize'
			: ''}"
		style="transform: scale({zoom}); transform-origin: center center; transition: transform 120ms ease-out;"
		onpointerdown={handlePointerDown}
		onpointermove={handlePointerMove}
		onpointerup={handlePointerUp}
		onpointercancel={handlePointerUp}
	>
		{#if afterSrc && mode === 'result'}
			<img
				src={afterSrc}
				alt="Résultat détouré"
				draggable="false"
				class="block max-h-[calc(100vh-180px)] max-w-[calc(100vw-600px)] object-contain"
			/>
		{:else if afterSrc && mode === 'compare'}
			<!-- Couche de base : Résultat (Après) -->
			<img
				src={afterSrc}
				alt="Après détourage"
				draggable="false"
				class="block max-h-[calc(100vh-180px)] max-w-[calc(100vw-600px)] object-contain"
			/>

			<!-- Couche superposée : Original (Avant), masquée à droite du curseur -->
			<div
				class="pointer-events-none absolute inset-0 flex items-center justify-center overflow-hidden"
				style="clip-path: inset(0 {100 - splitPercent}% 0 0);"
			>
				<img
					src={beforeSrc}
					alt="Avant détourage"
					draggable="false"
					class="h-full w-full object-contain"
				/>
			</div>

			<!-- Ligne & Poignée du slider -->
			<div
				class="pointer-events-none absolute top-0 bottom-0 z-10 w-0.5 bg-[#00D1B2] shadow-[0_0_12px_rgba(0,209,178,0.8)]"
				style="left: {splitPercent}%;"
			></div>

			<div
				role="slider"
				tabindex="0"
				aria-label="Comparaison Avant / Après"
				aria-valuemin={0}
				aria-valuemax={100}
				aria-valuenow={Math.round(splitPercent)}
				onkeydown={handleKeyDown}
				style="left: {splitPercent}%;"
				class="absolute top-1/2 z-20 flex h-9 w-9 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border-2 border-[#00D1B2] bg-zinc-950/90 text-[#00D1B2] shadow-lg transition-transform hover:scale-105 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#00D8FF]"
			>
				<MoveHorizontal class="h-4 w-4" />
			</div>

			<!-- Badges discrets Avant / Après -->
			<span
				class="pointer-events-none absolute top-3 left-3 rounded-md bg-zinc-950/75 px-2 py-0.5 font-mono text-[11px] text-zinc-200 backdrop-blur-sm"
			>
				Avant
			</span>
			<span
				class="pointer-events-none absolute top-3 right-3 rounded-md bg-zinc-950/75 px-2 py-0.5 font-mono text-[11px] text-[#00D1B2] backdrop-blur-sm"
			>
				Après
			</span>
		{:else}
			<img
				src={beforeSrc}
				alt="Aperçu source"
				draggable="false"
				class="block max-h-[calc(100vh-180px)] max-w-[calc(100vw-600px)] object-contain"
			/>
		{/if}
	</div>
</div>
