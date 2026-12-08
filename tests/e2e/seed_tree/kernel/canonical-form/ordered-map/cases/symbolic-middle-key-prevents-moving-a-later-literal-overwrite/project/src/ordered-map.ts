export function labels(middle: string): ReadonlyMap<string, string> {
  return new Map<string, string>([['a', 'old'], [middle, 'middle'], ['a', 'new']]);
}
