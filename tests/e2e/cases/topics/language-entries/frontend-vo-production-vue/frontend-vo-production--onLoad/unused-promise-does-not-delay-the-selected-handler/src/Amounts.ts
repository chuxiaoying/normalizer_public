/** @N entryState */
const state = { sent: false };
interface Reader { request(): Promise<void>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const pending = reader.request();
  state.sent = true;
}
