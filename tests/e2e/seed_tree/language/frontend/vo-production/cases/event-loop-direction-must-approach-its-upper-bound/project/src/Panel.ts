/** @N entryState */
const panel = {count: 0};
export function onClick(): void {
    for (let index = 0; index < 2; index--) {
        panel.count = index;
    }
}
