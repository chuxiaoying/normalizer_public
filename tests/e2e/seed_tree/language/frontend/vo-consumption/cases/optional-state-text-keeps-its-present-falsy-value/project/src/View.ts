/** @N entryState */
const view: { label?: string } = {label: ""};
/** @N componentProp Card#one.label */
export function read(): string {
  return view.label ?? "missing";
}
