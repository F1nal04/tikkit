<script lang="ts">
  import { Input } from '#lib/components/ui/input/index.ts'
  import { Label } from '#lib/components/ui/label/index.ts'
  import { NativeSelect, NativeSelectOption } from '#lib/components/ui/native-select/index.ts'
  import { Textarea } from '#lib/components/ui/textarea/index.ts'

  type Option = { value: string; label: string }
  type Props = {
    label: string
    name: string
    value?: string
    type?: string
    hint?: string
    /** Already translated, e.g. `fieldText(t, fields.name?.[0])`. */
    error?: string
    autocomplete?: AutoFill
    required?: boolean
    /** Renders a select instead of an input. */
    options?: Option[]
    /** Renders a textarea instead of an input. */
    multiline?: boolean
  }
  // Binding `value` keeps what the user typed when a request fails and the form re-renders.
  let { label, name, value = $bindable(''), type = 'text', hint, error, autocomplete, required, options, multiline }: Props = $props()
  let describedBy = $derived([hint && `${name}-hint`, error && `${name}-error`].filter(Boolean).join(' ') || undefined)
</script>

<div class="field">
  <Label for={name}>{label}</Label>
  {#if options}
    <NativeSelect id={name} {name} {required} bind:value aria-invalid={!!error} aria-describedby={describedBy} class="h-10">
      {#each options as option (option.value)}<NativeSelectOption value={option.value}>{option.label}</NativeSelectOption>{/each}
    </NativeSelect>
  {:else if multiline}
    <Textarea id={name} {name} {required} rows={6} bind:value aria-invalid={!!error} aria-describedby={describedBy} class="min-h-32" />
  {:else}
    <Input
      id={name}
      {name}
      type={type as 'text'}
      {autocomplete}
      {required}
      bind:value
      aria-invalid={!!error}
      aria-describedby={describedBy}
      class="h-10"
    />
  {/if}
  {#if hint}<span id="{name}-hint" class="hint">{hint}</span>{/if}
  {#if error}<span id="{name}-error" class="error">{error}</span>{/if}
</div>
