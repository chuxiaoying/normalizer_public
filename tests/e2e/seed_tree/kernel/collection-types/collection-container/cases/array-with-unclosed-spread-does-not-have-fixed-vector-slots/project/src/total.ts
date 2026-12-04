export function total(values: readonly number[]): boolean {
  const appended = [...values, 2];
  if (appended.length !== values.length + 1 || appended[values.length] !== 2) return false;
  return values.every((value, index) => Object.is(appended[index], value));
}
