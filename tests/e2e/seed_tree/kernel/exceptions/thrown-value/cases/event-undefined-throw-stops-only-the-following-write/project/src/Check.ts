/** @N entryState */
const panel = {ready: false};

export function check(blocked: boolean): void {
    panel.ready = false;
    if (blocked) throw undefined;
    panel.ready = true;
}
