/** @N entryState */
const state = { count: 0 };

export function onLoad(values: boolean[]): void {
  state.count = values.length;
}
