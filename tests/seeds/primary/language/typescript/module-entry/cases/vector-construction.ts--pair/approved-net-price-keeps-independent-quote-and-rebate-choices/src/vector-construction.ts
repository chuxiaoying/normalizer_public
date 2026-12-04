export function pair(approved: boolean, quoted: boolean, member: boolean): readonly number[] {
  const gross = quoted ? 20 : 30;
  const rebate = member ? 2 : 7;
  return [approved ? gross - rebate : 0];
}
