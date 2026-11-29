/** @N entryState */
const counter = {count: 0};

export function onClick(): void {
  counter.count = 0.1 + 0.2;
  counter.count += 0.1;
}
