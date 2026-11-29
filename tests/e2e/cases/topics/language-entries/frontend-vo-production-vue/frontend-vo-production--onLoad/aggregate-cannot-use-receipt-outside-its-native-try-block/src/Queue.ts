/** @N entryState */
const dashboard = { count: 0 };
type Ticket = { request: number };
class QueueUnavailable extends Error {}
interface Queue {
  /** @N rejects QueueUnavailable */
  read(): Promise<Ticket[]>;
}
/** @N external */
declare const queue: Queue;
export async function onLoad(): Promise<void> {
  try {
    const rows = await queue.read();
  } catch (error) {
    throw error;
  }
  let count: number;
  /* @normalizer-ir count = count from rows as row */
  dashboard.count = count;
}
