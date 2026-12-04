/** @N entryState */
const inventory = { firstQuantity: 0 };
// Stock-line ids are unique and stable; restock priorities can tie.
type StockLine = { id: number; priority: number; available: number };
interface Reader {
  read(): Promise<StockLine[]>;
}
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  const fallback: number = 1.25;
  let quantity: number;
  /* @normalizer-ir quantity = first from rows as stock
      where false order by stock.priority, stock.id yield stock.available else fallback */
  inventory.firstQuantity = quantity;
}
