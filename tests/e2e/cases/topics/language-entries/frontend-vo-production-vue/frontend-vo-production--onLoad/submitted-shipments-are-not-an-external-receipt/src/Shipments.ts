/** @N entryState */
const manifest = { pendingDockCount: 0 };
type Shipment = { dock: string; pending: boolean };

export async function onLoad(submitted: Shipment[]): Promise<void> {
  let count: number;
  /* @normalizer-ir count = count distinct from submitted as shipment where shipment.pending yield shipment.dock */
  manifest.pendingDockCount = count;
}
