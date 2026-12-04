/** @N entryState */
const state = {total: 0};
type Line = { amount: number };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(useCount: boolean): Promise<void> {
  const rows = await reader.read();
  let total: number;
  /* @normalizer-ir total = count from rows as row where false */
  state.total = useCount ? total : 0.5;
}
