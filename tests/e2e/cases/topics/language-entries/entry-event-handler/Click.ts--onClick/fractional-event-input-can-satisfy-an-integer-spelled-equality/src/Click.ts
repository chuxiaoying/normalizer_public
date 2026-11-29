/** @N entryState */
const counter = {count: 0};

export function onClick(value: number): void {
  counter.count = value + value === 3 ? 1 : 0;
}
