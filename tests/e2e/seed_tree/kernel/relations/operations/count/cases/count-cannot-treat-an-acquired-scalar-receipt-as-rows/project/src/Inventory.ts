/** @N entryState */
const inventory = { currentCount: 0 };
class InventoryUnavailable extends Error {}
interface Reader {
  /** @N rejects InventoryUnavailable */
  readCount(): Promise<number>;
}
/** @N external */
declare const reader: Reader;
export async function onLoad(): Promise<void> {
  const receipt = await reader.readCount();
  let total: number;
  /* @normalizer-ir total = count from receipt as row */
  inventory.currentCount = total;
}
