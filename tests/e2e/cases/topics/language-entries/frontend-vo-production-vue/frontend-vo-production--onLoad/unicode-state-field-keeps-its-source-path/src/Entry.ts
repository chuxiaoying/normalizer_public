/** @N entryState */
const state = { inner: { 数量: 0 } };
export function onLoad(units: number): void { state.inner.数量 = units + 1; }
