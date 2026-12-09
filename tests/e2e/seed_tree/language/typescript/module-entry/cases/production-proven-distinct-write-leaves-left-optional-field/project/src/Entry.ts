interface Input { amount?: number }
/** @N entryState */
const state = { present: false, total: 0 };
export function onLoad(left: Input, right: Input): void {
  if (left !== right) {
    right.amount = 3;
    state.present = "amount" in left;
    state.total = left.amount ?? 7;
  }
}
