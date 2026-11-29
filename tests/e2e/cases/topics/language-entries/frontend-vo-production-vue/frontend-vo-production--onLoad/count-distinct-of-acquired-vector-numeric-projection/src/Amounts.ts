/** @N entryState */
const state = {total: 0};
type Line = { amount: number };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let total: number;
  /* @normalizer-ir total = count distinct from rows as row yield row.amount */
  state.total = total;
}
