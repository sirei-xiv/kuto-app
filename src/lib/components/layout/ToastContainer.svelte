<script lang="ts">
	import { AlertCircle, CheckCircle2, Info, X } from 'lucide-svelte';
	import { appState } from '$lib/stores/appState.svelte';
</script>

{#if appState.toasts.length > 0}
	<div
		class="pointer-events-none fixed right-4 bottom-4 z-50 flex w-80 flex-col gap-2"
		role="status"
		aria-live="polite"
	>
		{#each appState.toasts as toast (toast.id)}
			<div
				class="pointer-events-auto flex items-start gap-2.5 rounded-lg border bg-zinc-900/95 p-3 shadow-xl backdrop-blur-sm {toast.kind ===
				'error'
					? 'border-rose-500/40'
					: toast.kind === 'success'
						? 'border-[#00D1B2]/40'
						: 'border-[#00D8FF]/40'}"
			>
				{#if toast.kind === 'success'}
					<CheckCircle2 class="mt-0.5 h-4 w-4 shrink-0 text-[#00D1B2]" />
				{:else if toast.kind === 'error'}
					<AlertCircle class="mt-0.5 h-4 w-4 shrink-0 text-rose-500" />
				{:else}
					<Info class="mt-0.5 h-4 w-4 shrink-0 text-[#00D8FF]" />
				{/if}

				<div class="min-w-0 flex-1">
					<p class="text-xs font-medium text-zinc-100">{toast.title}</p>
					{#if toast.description}
						<p class="mt-0.5 text-[11px] leading-relaxed text-zinc-400">
							{toast.description}
						</p>
					{/if}
				</div>

				<button
					type="button"
					onclick={() => appState.dismissToast(toast.id)}
					class="rounded p-0.5 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
					aria-label="Fermer la notification"
				>
					<X class="h-3.5 w-3.5" />
				</button>
			</div>
		{/each}
	</div>
{/if}
