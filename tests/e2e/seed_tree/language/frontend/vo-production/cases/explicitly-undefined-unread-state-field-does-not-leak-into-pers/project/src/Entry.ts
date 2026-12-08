/** @N entryState */
const view: { count: number; label?: string } = { count: 0, label: undefined };
export function onClick(): void { view.count = 1; }
