<!--
  The few icons the app shows, drawn inline. Paths and attributes are from Lucide (ISC license,
  https://lucide.dev); the @lucide/svelte runtime cost the queue its initial JavaScript budget.
  Every icon here is decorative, so it is always hidden from assistive technology.
-->
<script lang="ts">
  export type IconName = 'bell' | 'menu' | 'circle-alert' | 'circle-check' | 'info' | 'chevron-down'

  let { name, class: className, ...rest }: { name: IconName; class?: string; 'data-slot'?: string } = $props()
</script>

<svg
  xmlns="http://www.w3.org/2000/svg"
  width="24"
  height="24"
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  class={className}
  aria-hidden="true"
  {...rest}
>
  {#if name === 'bell'}
    <path d="M10.268 21a2 2 0 0 0 3.464 0" /><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326" />
  {:else if name === 'menu'}
    <path d="M4 5h16" /><path d="M4 12h16" /><path d="M4 19h16" />
  {:else if name === 'circle-alert'}
    <circle cx="12" cy="12" r="10" /><line x1="12" x2="12" y1="8" y2="12" /><line x1="12" x2="12.01" y1="16" y2="16" />
  {:else if name === 'circle-check'}
    <circle cx="12" cy="12" r="10" /><path d="m16 9-5.5 5.5L8 12" />
  {:else if name === 'info'}
    <circle cx="12" cy="12" r="10" /><path d="M12 16v-4" /><path d="M12 8h.01" />
  {:else}
    <path d="m6 9 6 6 6-6" />
  {/if}
</svg>
