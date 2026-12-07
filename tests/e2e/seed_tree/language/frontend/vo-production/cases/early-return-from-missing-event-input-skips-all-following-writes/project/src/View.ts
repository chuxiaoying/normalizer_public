/** @N entryState */
const view = { units: 0, ready: false };
export function handle(units?: number): void {
  if (units === undefined) return;
  view.units = units;
  view.ready = true;
}
