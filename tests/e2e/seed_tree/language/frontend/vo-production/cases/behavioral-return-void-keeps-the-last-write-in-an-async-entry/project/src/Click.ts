/** @N entryState */
const counter = { count: 0 };

export async function onClick(): Promise<void> {
    counter.count = 3;
    return void (counter.count += 1);
}
