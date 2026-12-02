/** @N entryState */
const state = { total: 0 };
interface Reader { read(): Promise<number[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(local: number[], prefer: boolean): Promise<void> {
  const supplied = await reader.read();
  let fromReceipt: number;
  /* @normalizer-ir fromReceipt = sum from supplied as amount yield amount */
  let fromInput: number;
  /* @normalizer-ir fromInput = sum from local as amount yield amount */
  state.total = prefer ? fromReceipt : fromInput;
}
