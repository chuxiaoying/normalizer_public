/** @N entryState */
const state: {caption: string} = {caption: ""};
type Line = { rank: number; memo: string };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let first: string;
  /* @normalizer-ir first = first from rows as r order by r.rank yield r.memo else "missing" */
  state.caption = first;
}
