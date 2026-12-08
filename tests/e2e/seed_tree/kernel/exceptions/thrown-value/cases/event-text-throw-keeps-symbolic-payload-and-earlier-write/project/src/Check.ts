/** @N entryState */
const panel = {ready: false};

export function check(blocked: boolean, message: string): void {
    panel.ready = false;
    if (blocked) throw message;
    panel.ready = true;
}
