type Memo = string | null;
/** @N entryState */
const state: {size: number} = {size: 0};
interface Receiver { receive(memo: Memo): Promise<number>; }
/** @N external */
declare const receiver: Receiver;

export async function onLoad(memo: Memo): Promise<void> {
  const size = await receiver.receive(memo);
  state.size = size;
}
