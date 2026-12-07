/** @N entryState */
const view = { units: 9 };
export function handle(units?: number): void {
  if (undefined === units) {
    view.units = 0;
  } else {
    view.units = units;
  }
}
