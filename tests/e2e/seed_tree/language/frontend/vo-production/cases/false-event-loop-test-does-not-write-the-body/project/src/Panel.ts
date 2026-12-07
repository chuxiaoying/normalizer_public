/** @N entryState */
const panel = {current: 0};
export function onClick(): void {
    for (let index = 4; index < 1; index++) {
        panel.current = index;
    }
    panel.current = 6;
}
