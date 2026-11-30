/** @N entryState */
const manifest = { quantity: 0 };
type Shipment = { quantity: number };

export async function onLoad(submitted: Shipment[]): Promise<void> {
  let total: number;
  /* @normalizer-ir total = sum from submitted as shipment yield sum from shipment as quantity yield quantity */
  manifest.quantity = total;
}
