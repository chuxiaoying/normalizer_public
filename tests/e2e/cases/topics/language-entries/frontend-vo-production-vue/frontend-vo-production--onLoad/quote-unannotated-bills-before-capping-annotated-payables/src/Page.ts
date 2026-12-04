/** @N entryState */
const state = {payable: 0};
type Bill = {amount: number; note: string | null};
interface Bills { read(): Promise<Bill[]>; }
interface Limits { quote(total: number): Promise<number>; }
/** @N external */
declare const bills: Bills;
/** @N external */
declare const limits: Limits;
export async function onLoad(): Promise<void> {
 const rows = await bills.read();
 let total: number;
 /* @normalizer-ir total = sum from rows as b where b.note == b.note yield b.amount */
 let unannotated: number;
 /* @normalizer-ir unannotated = sum from rows as b where b.note IS NULL yield b.amount */
 const quota = await limits.quote(unannotated);
 state.payable = total > quota ? quota : total;
}
