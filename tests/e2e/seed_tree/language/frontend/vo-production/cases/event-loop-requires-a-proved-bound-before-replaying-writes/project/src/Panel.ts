/** @N entryState */
const panel = {current: 0};
export function onClick(count: number): void {
    for (let index = 0; index < count; index++) panel.current = index;
}
