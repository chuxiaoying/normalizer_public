export function pair(active: boolean, ready: boolean): readonly number[] {
  return active ? [1, ready ? 2 : 3] : [1, 4];
}
