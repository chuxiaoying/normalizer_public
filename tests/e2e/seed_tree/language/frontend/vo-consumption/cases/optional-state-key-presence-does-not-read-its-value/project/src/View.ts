/** @N entryState */
const view: {note?: string} = {note: undefined};
/** @N componentProp Card#one.visible */
export function read(): boolean {
  return "note" in view;
}
