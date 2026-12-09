/** @N entryState */
const state: {x?: number; total: number} = {total: 0};
export async function onLoad(): Promise<void> {
  state.total = "x" in state ? 1 : 7;
}
