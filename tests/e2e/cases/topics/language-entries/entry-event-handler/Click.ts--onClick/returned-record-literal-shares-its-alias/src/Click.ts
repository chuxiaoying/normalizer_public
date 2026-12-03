type Row = { units: number };
/** @N entryState */
const counter = { count: 0 };
function make(input: number): Row {
  return { units: input + 2 };
}
export function onClick(input: number): void {
  const row = make(input);
  const alias = row;
  alias.units += 3;
  counter.count = row.units;
}
