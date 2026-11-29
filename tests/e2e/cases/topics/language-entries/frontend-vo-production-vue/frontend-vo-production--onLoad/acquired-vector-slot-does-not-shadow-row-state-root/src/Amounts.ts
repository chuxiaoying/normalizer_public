/** @N entryState */
const row = {total: 0};
type Line = { memo: string | null };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let total: number;
  /* @normalizer-ir total = count from rows as entry yield entry.memo */
  row.total = total;
}
