/** @N entryState */
const dashboard = { decisions: 0 };
class QueueUnavailable extends Error {}
interface Queue {
  /** @N rejects QueueUnavailable */
  read(): Promise<boolean[]>;
}
/** @N external */
declare const queue: Queue;
export async function onLoad(): Promise<void> {
  const flags = await queue.read();
  let count: number;
  /* @normalizer-ir count = count from flags as flag yield flag.enabled */
  dashboard.decisions = count;
}
