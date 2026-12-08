/** @N entryState */
const state = { amount: 0 };

/** @N componentProp Notice#feedback.role */
export function noticeRole(): string {
  return state.amount !== 0 ? "alert" : "status";
}
