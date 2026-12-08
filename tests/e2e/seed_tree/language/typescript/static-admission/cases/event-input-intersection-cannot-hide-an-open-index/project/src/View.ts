/** @N entryState */
const view = { total: 0 };

export async function onLoad(input: {[key: string]: number} & {total: number}): Promise<void> {
    view.total = input.total;
}
