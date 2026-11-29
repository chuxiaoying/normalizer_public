/** @N entryState */
const state = {total: 0};
type Line = { memo: string | null };
interface Reader {
  readArchive(): Promise<Line[]>;
  progress(): Promise<number>;
  readCurrent(): Promise<Line[]>;
}
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const archived = await reader.readArchive();
  const progress = await reader.progress();
  const current = await reader.readCurrent();
  let total: number;
  /* @normalizer-ir total = count from archived as row yield row.memo */
  state.total = total;
}
