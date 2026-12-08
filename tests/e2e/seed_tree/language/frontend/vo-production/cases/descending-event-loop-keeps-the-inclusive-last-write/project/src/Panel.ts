/** @N entryState */
const panel = {current: 0, previous: 0};
export function onClick(): void {
    for (let index = 2; index >= 0; index--) {
        panel.current = index;
        panel.previous = index + 1;
    }
}
