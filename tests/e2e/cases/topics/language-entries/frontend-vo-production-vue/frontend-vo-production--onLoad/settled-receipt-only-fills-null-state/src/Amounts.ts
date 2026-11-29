/** @N entryState */
const state: {caption: string | null} = {caption: null};
type Line = { memo: string };
interface Reader { read(): Promise<Line>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const item = await reader.read();
  state.caption ??= item.memo;
}
