/** @N entryState */
const draft = { units: 0, memo: "" };
export async function onLoad(): Promise<void> {
  draft.units = 7;
}
