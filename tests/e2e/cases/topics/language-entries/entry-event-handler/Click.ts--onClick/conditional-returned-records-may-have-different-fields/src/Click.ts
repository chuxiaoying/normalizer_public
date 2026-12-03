type Row = { units: number };
type RowWithOptions = { units: number; options: number[] };
/** @N entryState */
const counter = { count: 0 };
function read(input: number): Row {
  return { units: input + 2 };
}
function readWithOptions(options: number[]): RowWithOptions {
  return { units: 2, options };
}
export function onClick(choose: boolean, input: number, options: number[]): void {
  const row = choose ? read(input) : readWithOptions(options);
  counter.count = row.units;
}
