/** @N entryState */
const view = { total: 0 };

export async function onLoad(input: {bonus?: number} & {total: number}): Promise<void> {
    view.total = "bonus" in input ? 2 : 7;
}
