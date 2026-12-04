type Reply = {count: number};
interface Reports { read(): Promise<Reply>; }
/** @N external */
declare const reports: Reports;

export async function pair(enabled: boolean): Promise<readonly number[]> {
  const reply = await reports.read();
  const count = reply.count;
  if (enabled) return [count, 1];
  return [count, 2];
}
