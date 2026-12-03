/** @N entryState */
const state = { result: 0 };
type Line = { rank: number; memo: string | null };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let selected: number;
  /* @normalizer-ir selected = count from rows as r where r.memo == r.memo */
  state.result = selected;
}