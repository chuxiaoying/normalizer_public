/** @N entryState */
const view = { units: 0 };
export function handle(units?: number): void {
  if (units !== undefined) {
    view.units = units;
  }
}
