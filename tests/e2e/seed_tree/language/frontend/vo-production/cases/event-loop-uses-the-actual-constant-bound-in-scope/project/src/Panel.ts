/** @N entryState */
const panel = {current: 0};
export function onClick(): void {
    const first = 3;
    const last = 4;
    for (let index = first; index <= last; index++) {
        panel.current = index;
    }
}
