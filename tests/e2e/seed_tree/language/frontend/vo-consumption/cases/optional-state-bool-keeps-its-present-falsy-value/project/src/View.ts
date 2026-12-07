/** @N entryState */
const view: { visible?: boolean } = {visible: false};
/** @N componentProp Card#one.visible */
export function read(): boolean {
  return view.visible ?? true;
}
