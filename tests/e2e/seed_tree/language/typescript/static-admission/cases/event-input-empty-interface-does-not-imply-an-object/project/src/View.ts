interface Quote {}
/** @N entryState */
const view = { total: 0 };

export async function onLoad(input: Quote): Promise<void> {
    view.total = 7;
}
