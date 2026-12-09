type Line = { id: number };
interface Reader {
  fetch(): Promise<Line[]>;
}
/** @N external */
declare const reader: Reader;
/** @N entryState */
const state = { amount: 0 };

export async function onLoad(): Promise<void> {
  const rows = await reader.fetch();
  let total: 0;
  /* @normalizer-ir total = count from rows as row */
  state.amount = total;
}
