/** @N entryState */
const state: {isNull: boolean} = {isNull: false};
type Line = { rank: number; memo: string | null };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let first: string | null;
  /* @normalizer-ir first = first from rows as r order by r.rank yield r.memo else "missing" */
  state.isNull = null === first;
}
