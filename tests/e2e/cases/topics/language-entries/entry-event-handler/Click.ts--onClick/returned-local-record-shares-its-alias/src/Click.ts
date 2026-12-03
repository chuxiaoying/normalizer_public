type Row = { units: number };
/** @N entryState */
const counter = { count: 0 };
function make(input: number): Row {
  const row = { units: input };
  row.units += 2;
  return row;
}
export function onClick(input: number): void {
  const row = make(input);
  const alias = row;
  alias.units += 3;
  counter.count = row.units;
}
