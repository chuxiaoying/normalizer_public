type Reply = {count: number};
interface Reports {
  read(): Promise<Reply>;
  decimalTotal(): Promise<number>;
}
/** @N external */
declare const reports: Reports;

export async function pair(enabled: boolean): Promise<readonly number[]> {
  const reply = await reports.read();
  const total = await reports.decimalTotal();
  if (enabled) return [reply.count, total, 3];
  return [reply.count, total, 4];
}
