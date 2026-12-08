function init(): string { return "x"; }
/** @N entryState */
const view: { count: number; label?: string } = { count: 0, label: init() };
export function onClick(): void { view.count = 1; }
