<script lang="ts">
	// A plain <label> instead of bits-ui's Label.Root: the primitive only adds a mousedown guard, and
	// bits-ui on every page (Field, LanguageSelect) cost the queue its initial JavaScript budget.
	import type { HTMLLabelAttributes } from "svelte/elements";
	import { cn, type WithElementRef } from "#lib/utils.ts";

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithElementRef<HTMLLabelAttributes> = $props();
</script>

<label
	bind:this={ref}
	data-slot="label"
	class={cn(
		"flex items-center gap-2 text-sm leading-none font-medium select-none group-data-[disabled=true]:pointer-events-none group-data-[disabled=true]:opacity-50 peer-disabled:cursor-not-allowed peer-disabled:opacity-50",
		className
	)}
	{...restProps}
>
	{@render children?.()}
</label>
