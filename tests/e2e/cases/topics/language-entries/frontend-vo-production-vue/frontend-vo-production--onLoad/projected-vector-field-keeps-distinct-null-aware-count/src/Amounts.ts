/** @N entryState */
const state = {total: 0};
type Memo = string | null;
type Line = { memo: Memo };
type Label = { text: Memo };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let labels: Label[];
  /* @normalizer-ir labels = from rows as item yield { text: item.memo } */
  let total: number;
  /* @normalizer-ir total = count distinct from labels as row yield row.text */
  state.total = total;
}
