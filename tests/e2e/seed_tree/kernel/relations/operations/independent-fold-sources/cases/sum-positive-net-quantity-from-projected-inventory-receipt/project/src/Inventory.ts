/** @N entryState */
const inventory = { readyQuantity: 0 };
type StockLine = { id: number; priority: number; available: number; reserved: number };
type StockBalance = { quantity: number };
class InventoryUnavailable extends Error {}
interface Reader {
  /** @N rejects InventoryUnavailable */
  read(): Promise<StockLine[]>;
}
/** @N external */
declare const reader: Reader;
export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let balances: StockBalance[];
  /* @normalizer-ir balances = from rows as stock yield { quantity: stock.available - stock.reserved } */
  let total: number;
  /* @normalizer-ir total = sum from balances as balance where balance.quantity > 0 yield balance.quantity */
  inventory.readyQuantity = total;
}
