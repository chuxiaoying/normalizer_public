/** @N entryState */
const view: {note: string; title: string} = {note: "start", title: "headline"};
/** @N componentProp Card#one.label */
export function read(): string {
  const original = "note";
  const key = original;
  return view[key];
}
