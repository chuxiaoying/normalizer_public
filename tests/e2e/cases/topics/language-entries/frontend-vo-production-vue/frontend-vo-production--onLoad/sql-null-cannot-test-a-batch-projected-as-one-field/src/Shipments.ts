/** @N entryState */
const totals: { missing: number } = { missing: 0 };
type Shipment = { quantity: number };
type Manifest = { cargo: Shipment[] };
interface Dispatch { read(): Promise<Shipment[]>; }
/** @N external */
declare const dispatch: Dispatch;

export async function onLoad(): Promise<void> {
  const shipments = await dispatch.read();
  let cargo: Shipment[];
  /* @normalizer-ir cargo = from shipments as s yield { quantity: s.quantity } */
  let manifests: Manifest[];
  /* @normalizer-ir manifests = from cargo as s yield { cargo: cargo } */
  let missing: number;
  /* @normalizer-ir missing = count from manifests as m where m.cargo IS NULL */
  totals.missing = missing;
}
