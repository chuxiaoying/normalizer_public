export function total(flag: boolean, control: boolean, first: number, second: number, otherwise: number): number {
  const selected = flag
    ? {line: control ? {amount: first} : {amount: second}}
    : {line: {amount: otherwise}};
  return selected["line"].amount;
}
