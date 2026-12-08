export function match(code: string): boolean {
  return code === '\uD800\uDC00' || code === '\uD801' ||
    code === '\uE000' || code === '\uD800';
}
