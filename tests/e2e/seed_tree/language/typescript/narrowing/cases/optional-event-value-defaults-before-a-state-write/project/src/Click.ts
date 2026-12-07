/** @N entryState */
const counter = {count: 0};

export function onClick(amount?: number): void {
  counter.count = amount ?? 7;
}
