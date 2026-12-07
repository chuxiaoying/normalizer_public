/** @N entryState */
const panel = {current: 0, next: 0, ready: false};
export function onClick(stop: boolean): void {
    for (let index = 0; index < 2; index++) {
        panel.current = index;
        if (stop) return;
        panel.next = index + 10;
    }
    panel.ready = true;
}
