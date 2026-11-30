/** @N entryState */
const totals = { accounts: 0 };
type Invoice = { account: number };

export async function onLoad(pending: Invoice[], posted: Invoice[]): Promise<void> {
  let count: number;
  /* @normalizer-ir count = count distinct union pending.account, posted.account */
  totals.accounts = count;
}
