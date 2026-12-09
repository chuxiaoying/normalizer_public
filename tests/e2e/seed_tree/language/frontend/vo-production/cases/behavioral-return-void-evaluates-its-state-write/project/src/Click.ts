/** @N entryState */
const counter = { count: 0 };

export function onClick(): void {
    counter.count = 3;
    return void (counter.count = 4);
}
