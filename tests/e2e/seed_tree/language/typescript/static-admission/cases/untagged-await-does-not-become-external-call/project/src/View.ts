/** @N entryState */
const view = {total: 0, hits: 0};
async function read(): Promise<number> {
    view.hits = view.hits + 1;
    return 3;
}
export async function onLoad(): Promise<void> {
    view.total = await read();
}
