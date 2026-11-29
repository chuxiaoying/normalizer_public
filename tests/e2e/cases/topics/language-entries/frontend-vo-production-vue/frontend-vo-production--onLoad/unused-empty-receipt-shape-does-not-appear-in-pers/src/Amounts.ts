/** @N entryState */
const state = { done: false };
type EmptyReceipt = {};
interface Reader { read(): Promise<EmptyReceipt>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  state.done = true;
}
