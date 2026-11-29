/** @N entryState */
const state: {caption: string} = {caption: ""};

type Memo = null | string;
interface Reader { read(): Promise<Memo>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const memo = await reader.read();
  state.caption = memo ?? "fallback";
}
