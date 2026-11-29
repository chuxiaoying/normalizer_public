/** @N entryState */
const inventory = { activeBinCount: 0 };
type StockLine = { binCode: string; available: number };
class InventoryUnavailable extends Error {}
interface Reader {
  /** @N rejects InventoryUnavailable */
  read(): Promise<StockLine[]>;
}
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let active: number;
  /* @normalizer-ir active = count distinct from rows as stock where stock.available > 0 yield stock.binCode */
  inventory.activeBinCount = active;
}
