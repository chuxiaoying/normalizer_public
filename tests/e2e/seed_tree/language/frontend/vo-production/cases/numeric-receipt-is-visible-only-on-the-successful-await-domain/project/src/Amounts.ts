/** @N entryState */
const state = {total: 0};
class AmountError extends Error {}
interface Reader {
  /** @N rejects AmountError */
  read(): Promise<number>;
}
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  try {
    const amount = await reader.read();
    state.total = amount + 0.5;
  } catch (error) {
    state.total = 0;
    throw error;
  }
}
