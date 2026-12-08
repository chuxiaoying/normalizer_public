/** @N entryState */
const view = { total: 0 };

export async function onLoad(value: { n: number } & { m: number }): Promise<void> {
  view.total = value.n + value.m;
}
