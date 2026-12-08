/** @N entryState */
const view: {note?: string} = {};
/** @N componentProp Card#one.visible */
export function read(): boolean {
  const original = "note";
  const key = original;
  return key in view;
}
