/** @N entryState */
const state = {total: 0};

type Quote = { amount: number };
interface Reader { read(): Promise<Quote>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const first = await reader.read();
  const second = await reader.read();
  state.total = first.amount + second.amount === 3 ? 1 : 0;
}
