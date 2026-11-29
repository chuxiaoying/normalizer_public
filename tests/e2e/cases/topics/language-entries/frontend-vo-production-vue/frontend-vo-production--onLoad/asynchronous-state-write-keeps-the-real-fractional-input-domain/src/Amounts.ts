/** @N entryState */
const state = {total: 0};

export async function onLoad(amount: number): Promise<void> {
  state.total = amount > 0 && amount < 1 ? 0.1 + 0.2 : 0;
}
