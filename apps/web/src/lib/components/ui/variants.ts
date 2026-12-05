import { type ClassValue, clsx } from 'clsx'

// The subset of tailwind-variants' `tv` the vendored components use: a base, single-choice
// variants, and defaults. Like `cn`, it only joins classes (see `#lib/utils.ts`).
type Variants = Record<string, Record<string, ClassValue>>
type Choice<V extends Variants> = { [K in keyof V]?: keyof V[K] }

export function tv<V extends Variants>(config: { base?: ClassValue; variants: V; defaultVariants?: Choice<V> }) {
  return (props: Choice<V> & { class?: ClassValue } = {}) =>
    clsx(
      config.base,
      Object.keys(config.variants).map((key) => {
        const choice = props[key] ?? config.defaultVariants?.[key]
        return choice === undefined ? undefined : config.variants[key]![choice as string]
      }),
      props.class,
    )
}

export type VariantProps<F> = F extends (props?: infer P) => string ? Omit<NonNullable<P>, 'class'> : never
