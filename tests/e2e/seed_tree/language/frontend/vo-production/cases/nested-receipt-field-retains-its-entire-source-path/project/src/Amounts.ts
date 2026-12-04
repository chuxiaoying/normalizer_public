/** @N entryState */
const state = { total: 0 };
type Detail = { memo: string; amount: number };
type Line = { detail: Detail; cleared: boolean };
interface Reader { read(): Promise<Line>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const item = await reader.read();
  state.total = item.detail.amount;
}
