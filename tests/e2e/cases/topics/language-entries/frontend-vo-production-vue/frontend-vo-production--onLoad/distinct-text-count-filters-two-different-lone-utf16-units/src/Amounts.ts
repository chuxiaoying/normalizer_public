/** @N entryState */
const state = {total: 0};
type Line = { memo: string };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  const first = "\uD800";
  const second = "\uD801";
  let total: number;
  /* @normalizer-ir total = count distinct from rows as row where row.memo != second and row.memo != first yield row.memo */
  state.total = total;
}
