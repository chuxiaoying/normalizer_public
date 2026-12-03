/** @N entryState */
const state = { result: false };
type Line = { rank: number; memo: string | null };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let selected: boolean;
  /* @normalizer-ir selected = first from rows as r where r.memo IS NOT NULL order by r.rank yield r.memo == "paid" else false */
  state.result = selected;
}