/** @N entryState */
const state: { message: string | null } = { message: null };

/** @N componentProp Notice#feedback.role */
export function noticeRole(): string {
  return state.message !== "" ? "alert" : "status";
}
