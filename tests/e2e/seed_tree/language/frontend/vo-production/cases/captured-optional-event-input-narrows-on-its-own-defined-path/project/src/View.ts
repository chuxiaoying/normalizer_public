/** @N entryState */
const view = { units: 0 };
export function handle(units?: number): void {
  const acquired = units;
  if (acquired !== undefined) {
    view.units = acquired;
  }
}
