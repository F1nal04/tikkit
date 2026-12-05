<script lang="ts">
	// A plain element instead of bits-ui's Separator.Root, so the app needs no bits-ui at all.
	import type { HTMLAttributes } from "svelte/elements";
	import { cn, type WithElementRef } from "#lib/utils.ts";

	let {
		ref = $bindable(null),
		class: className,
		"data-slot": dataSlot = "separator",
		orientation = "horizontal",
		decorative = true,
		...restProps
	}: WithElementRef<HTMLAttributes<HTMLDivElement>> & {
		"data-slot"?: string;
		orientation?: "horizontal" | "vertical";
		/** Purely visual (the default) is hidden from assistive technology. */
		decorative?: boolean;
	} = $props();
</script>

<div
	bind:this={ref}
	data-slot={dataSlot}
	data-orientation={orientation}
	role={decorative ? "none" : "separator"}
	aria-orientation={decorative || orientation === "horizontal" ? undefined : orientation}
	class={cn(
		"bg-border shrink-0 data-[orientation=horizontal]:h-px data-[orientation=horizontal]:w-full data-[orientation=vertical]:min-h-full data-[orientation=vertical]:w-px",
		className
	)}
	{...restProps}
></div>
