/** @N entryState */
const view: {note: string} = {note: ""};
/** @N componentProp Card#one.visible */
export function read(): boolean {
  const key = "note";
  return key in view;
}
