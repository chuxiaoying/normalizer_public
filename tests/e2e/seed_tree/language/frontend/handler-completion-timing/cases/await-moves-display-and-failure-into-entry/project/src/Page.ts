/** @N entryState */
const state = { total: 0 };

class ReadError extends Error {}
interface Reader {
  /** @N rejects ReadError */
  read(): Promise<number>;
}
/** @N external */
declare const reader: Reader;

export async function onQuery(): Promise<void> {
  const total = await reader.read();
  state.total = total;
}
