/** @N entryState */
const state: {caption: string | null} = {caption: null};
type Memo = string | null;
type Line = { memo: Memo };
interface Reader { read(): Promise<Line>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(observed_1: string): Promise<void> {
  const item = await reader.read();
  state.caption = item.memo ?? observed_1;
}
