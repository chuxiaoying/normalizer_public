/** @N entryState */
const state: { message: string | null; previous: string } = { message: null, previous: "" };

function fill(message: string): void {
  state.message ||= message;
}

export function replaceNotice(): void {
  state.message = null;
  fill("queued");
  fill("not selected");
  state.previous = state.message ?? "";
}
