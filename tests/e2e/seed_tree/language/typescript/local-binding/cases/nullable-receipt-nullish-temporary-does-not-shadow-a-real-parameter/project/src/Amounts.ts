/** @N entryState */
const state: {caption: string | null} = {caption: null};
type Memo = string | null;
type Line = { memo: Memo };
interface Reader { read(): Promise<Line>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(observed_1: string): Promise<void> {
  const item = await reader.read();
  let selected: string;
  if (item.memo !== null) {
    const observed_1 = item.memo;
    selected = observed_1;
  } else {
    selected = observed_1;
  }
  state.caption = selected;
}
