interface Input { amount?: number }
/** @N entryState */
const state = { present: false, total: 0 };
export function onLoad(input: Input, set: boolean): void {
  const same = input;
  if (set) same.amount = 0;
  state.present = "amount" in input;
  state.total = input.amount ?? 7;
}
