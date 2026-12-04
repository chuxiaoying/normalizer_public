interface Reports { read(): Promise<number>; }
/** @N external */
declare const reports: Reports;

export async function pair(enabled: boolean): Promise<readonly number[]> {
  const count = await reports.read();
  if (enabled) return [count, 1];
  return [count, 2];
}
