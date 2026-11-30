/** @N entryState */
const state = { total: 0 };
type Leaf = { count: number };
type R0 = { left: Leaf; right: Leaf };
type R1 = { left: R0; right: R0 };
type R2 = { left: R1; right: R1 };
type R3 = { left: R2; right: R2 };
type R4 = { left: R3; right: R3 };
type R5 = { left: R4; right: R4 };
type R6 = { left: R5; right: R5 };
type R7 = { left: R6; right: R6 };
type R8 = { left: R7; right: R7 };
type R9 = { left: R8; right: R8 };
type R10 = { left: R9; right: R9 };
type R11 = { left: R10; right: R10 };
type R12 = { left: R11; right: R11 };
type Quote = { nested: R12 };
interface Reader { read(): Promise<Quote>; }
/** @N external */
declare const reader: Reader;
export async function onLoad(): Promise<void> {
    const quote = await reader.read();
    state.total = 1;
}
