/** @N entryState */
const view = { total: 0 };

export async function onLoad(input: {bonus?: number} & {total: number}): Promise<void> {
    view.total = input.total + (input.bonus ?? 0);
}
