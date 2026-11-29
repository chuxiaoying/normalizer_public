/** @N entryState */
const counter = {count: 0};

type ClickEvent = { amount: number };

export function onClick(event: ClickEvent): void {
  counter.count = event.amount + 0.5;
}
