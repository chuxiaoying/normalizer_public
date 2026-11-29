/** @N entryState */
const state = { total: 0 };
type Receipt = { amount: number; _amount2: number };
interface Reader { read(): Promise<Receipt>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const item = await reader.read();
  state.total = item._amount2 - item.amount;
}
