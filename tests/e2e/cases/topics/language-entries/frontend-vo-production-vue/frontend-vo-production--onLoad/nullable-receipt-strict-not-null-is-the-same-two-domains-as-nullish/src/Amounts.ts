/** @N entryState */
const state: {caption: string | null} = {caption: null};
type Memo = string | null;
type Line = { memo: Memo };
interface Reader { read(): Promise<Line>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const item = await reader.read();
  state.caption = item.memo !== null ? item.memo : "fallback";
}
