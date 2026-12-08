export function choose(
  prefix: boolean, values: readonly number[], more: readonly number[]
): readonly number[] {
  if (prefix) return [...values, ...more];
  return [...more, ...values];
}
