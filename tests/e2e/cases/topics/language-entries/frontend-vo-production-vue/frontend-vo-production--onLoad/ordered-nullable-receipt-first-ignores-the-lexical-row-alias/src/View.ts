/** @N entryState */
const state: {caption: string | null} = {caption: null};
type Line = { rank: number; memo: string | null };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let first: string | null;
  /* @normalizer-ir first = first from rows as item order by item.rank yield item.memo else "missing" */
  state.caption = first;
}
