export function total(ready: boolean, code: number): number {
  const items: readonly [number, string] = ready ? [code, "ok"] : [12, "skip"];
  return items[1] === "ok" ? items[0] : 91;
}
