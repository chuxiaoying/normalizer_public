/** @N entryState */
const state = { message: "" };

/** @N componentProp Notice#feedback.role */
export function noticeRole(): string {
  return state.message !== "" ? "alert" : "status";
}
