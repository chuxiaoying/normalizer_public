/** @N entryState */
const counter = {count: 0};

type ClickEvent = { values: number[] };

export function onClick(event: ClickEvent): void {
  const values = event.values;
  counter.count = values.length;
}
