export function sequence(): boolean {
  const values: readonly number[] = [1, 2];
  return values.every((value, index) => value > index);
}
