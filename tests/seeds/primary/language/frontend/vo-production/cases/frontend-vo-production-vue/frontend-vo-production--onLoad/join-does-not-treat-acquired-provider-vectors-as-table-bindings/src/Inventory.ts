/** @N entryState */
const inventory = { matchingCount: 0 };
type StockLine = { id: number; priority: number; available: number };
class InventoryUnavailable extends Error {}
interface Reader {
  /** @N rejects InventoryUnavailable */
  read(): Promise<StockLine[]>;
}
/** @N external */
declare const reader: Reader;
export async function onLoad(): Promise<void> {
  const current = await reader.read();
  const prior = await reader.read();
  let matching: number;
  /* @normalizer-ir matching = count from current as a join prior as b on a.id == b.id */
  inventory.matchingCount = matching;
}
