/** @N entryState */
const dashboard = { count: 0 };
type Ticket = { request: number; severity: number };
type TicketKey = { request: number };
class QueueUnavailable extends Error {}
interface Queue {
  /** @N rejects QueueUnavailable */
  read(): Promise<Ticket[]>;
}
/** @N external */
declare const queue: Queue;
export async function onLoad(): Promise<void> {
  const tickets = await queue.read();
  let urgent: TicketKey[];
  /* @normalizer-ir urgent = from tickets as t where t.severity > 2 yield { request: t.request } */
  let all: TicketKey[];
  /* @normalizer-ir all = from tickets as t yield { request: t.request } */
  let count: number;
  /* @normalizer-ir count = count from urgent as a join all as b on a.request == b.request */
  dashboard.count = count;
}
