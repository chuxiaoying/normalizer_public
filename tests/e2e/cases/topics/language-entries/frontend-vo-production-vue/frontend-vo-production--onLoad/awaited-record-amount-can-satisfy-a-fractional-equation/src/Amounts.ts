/** @N entryState */
const state = {total: 0};

type Quote = { amount: number };
interface Reader { read(): Promise<Quote>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const quote = await reader.read();
  state.total = quote.amount + quote.amount === 3 ? 1 : 0;
}
