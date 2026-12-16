<script lang="ts">
	let {
		checked = $bindable(false),
		disabled = false,
		ariaLabel
	}: {
		checked?: boolean;
		disabled?: boolean;
		ariaLabel?: string;
	} = $props();
</script>

<span class="relative inline-flex h-5 w-9 shrink-0 items-center">
	<input
		type="checkbox"
		role="switch"
		bind:checked
		{disabled}
		aria-label={ariaLabel}
		class="peer sr-only"
	/>
	<span
		class="h-5 w-9 rounded-full border border-zinc-700/80 bg-zinc-800 transition-colors duration-150 peer-checked:border-[#00D1B2] peer-checked:bg-[#00D1B2] peer-focus-visible:ring-2 peer-focus-visible:ring-[#00D8FF] peer-focus-visible:ring-offset-2 peer-focus-visible:ring-offset-zinc-950 peer-disabled:cursor-not-allowed peer-disabled:opacity-50"
	></span>
	<span
		class="pointer-events-none absolute left-0.5 h-4 w-4 rounded-full bg-zinc-300 shadow-xs transition-transform duration-150 peer-checked:translate-x-4 peer-checked:bg-zinc-950 peer-disabled:opacity-70"
	></span>
</span>
