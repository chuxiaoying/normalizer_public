/** @N entryState */
const inventory = { firstQuantity: 0 };
// Stock-line ids are unique and stable; restock priorities can tie.
type StockLine = { id: number; priority: number; available: number };
class InventoryUnavailable extends Error {}
interface Reader {
  /** @N rejects InventoryUnavailable */
  read(): Promise<StockLine[]>;
}
/** @N external */
declare const reader: Reader;

export async function onLoad(fallback: number): Promise<void> {
  const rows = await reader.read();
  let quantity: number;
  /* @normalizer-ir quantity = first from rows as stock
      order by stock.priority, stock.id yield stock.available else fallback */
  inventory.firstQuantity = quantity;
}
