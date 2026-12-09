/** @N entryState */
const draft = { summary: { units: 0, pending: false }, memo: "" };
export async function onLoad(): Promise<void> {
  draft.summary.units = 7;
}
