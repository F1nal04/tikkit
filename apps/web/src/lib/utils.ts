import { type ClassValue, clsx } from 'clsx'

/**
 * Joins class names. Unlike stock shadcn-svelte there is no tailwind-merge (it alone cost the
 * queue's initial JavaScript budget), so a class passed in never replaces a conflicting default:
 * the vendored components in `components/ui` carry the sizes the app uses, and callers only add.
 */
export function cn(...inputs: ClassValue[]) {
  return clsx(inputs)
}

// Prop helpers the shadcn-svelte components in `components/ui` import.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChild<T> = T extends { child?: any } ? Omit<T, 'child'> : T
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChildren<T> = T extends { children?: any } ? Omit<T, 'children'> : T
export type WithoutChildrenOrChild<T> = WithoutChildren<WithoutChild<T>>
export type WithElementRef<T, U extends HTMLElement = HTMLElement> = T & { ref?: U | null }
