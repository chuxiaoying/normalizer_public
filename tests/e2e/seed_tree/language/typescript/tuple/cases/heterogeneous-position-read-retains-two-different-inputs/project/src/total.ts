export function total(code: number, label: string): number {
  const {items} = {items: [code, label] as const};
  return items[1] === "ok" ? items[0] : 91;
}
