/** @N entryState */
const state = { count: 0 };

export function onLoad(units: number): void {
  const 数量 = units + 1;
  state.count = 数量;
}
