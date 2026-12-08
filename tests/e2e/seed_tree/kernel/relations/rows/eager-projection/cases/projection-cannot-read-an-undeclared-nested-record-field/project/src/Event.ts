/** @N entryState */
const state = {total: 0};
type Measure = { amount: number };
type Line = { measure: Measure };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let total: number;
  /* @normalizer-ir
     total = sum from rows as row
       where row.measure.amount > 0 and row.measure.amount < 1
       yield row.measure.missing
  */
  state.total = total;
}
