/** @N entryState */
const state = { inner: { 数量: 0 }, out: 0 };

export function onLoad(): void {
  state.out = state.inner.数量;
}
