type Reply = { pending: Promise<number> };
/** @N entryState */
const panel = {ready: false};
export function handle(value: Reply): void { panel.ready = true; }
