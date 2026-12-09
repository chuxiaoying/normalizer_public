/** @N entryState */
const state = { total: 0 };

class ReadError extends Error {}
interface Reader {
  /** @N rejects ReadError */
  read(): Promise<number>;
}
/** @N external */
declare const reader: Reader;

export function onQuery(): void {
  const pending = reader.read();
}
