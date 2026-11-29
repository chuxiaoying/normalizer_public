/** @N entryState */
const dashboard = { subtotal: "pending" };
type Ticket = { amount: number };
class QueueUnavailable extends Error {}
interface Queue {
  /** @N rejects QueueUnavailable */
  read(): Promise<Ticket[]>;
}
/** @N external */
declare const queue: Queue;
export async function onLoad(): Promise<void> {
  const tickets = await queue.read();
  let subtotal = "pending";
  /* @normalizer-ir subtotal += sum from tickets as t yield t.amount */
  dashboard.subtotal = subtotal;
}
