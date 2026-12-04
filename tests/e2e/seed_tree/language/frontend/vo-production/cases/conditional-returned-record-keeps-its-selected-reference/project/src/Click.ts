type Row = { units: number };
/** @N entryState */
const counter = { count: 0 };
function make(input: number): Row {
  return { units: input + 2 };
}
export function onClick(choose: boolean, input: number): void {
  const row = choose ? make(input) : make(0);
  counter.count = row.units;
}
