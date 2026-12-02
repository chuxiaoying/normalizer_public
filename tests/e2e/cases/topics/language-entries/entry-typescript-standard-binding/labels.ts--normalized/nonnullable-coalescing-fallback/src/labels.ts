import * as N from '@normalizer/stdlib';
export function normalized(raw: string): string {
  return N.defaultIfBlank('seed', raw ?? null);
}
