/** @N entryState */
const state = { error: "", notice: "" }

export function replaceNotice(): void {
  state.error = ""
  state.notice = "已保存"
}
