/** @N entryState */
const state = { ready: false };

/** @N componentProp Notice#feedback.role */
export function noticeRole(): string {
  return state.ready === true ? "alert" : "status";
}
