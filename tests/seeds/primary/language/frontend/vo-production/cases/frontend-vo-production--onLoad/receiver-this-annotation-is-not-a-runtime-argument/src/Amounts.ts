/** @N entryState */
const state = { total: 0 };
type InvocationReceiver = {};
interface Reader { read(this: InvocationReceiver, units: number): Promise<number>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(units: number): Promise<void> {
  const amount = await reader.read(units);
  state.total = amount;
}
