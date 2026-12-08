interface Quote { new (): { amount: number }; total: number }
/** @N entryState */
const view = { total: 0 };

export async function onLoad(input: Quote): Promise<void> {
    view.total = input.total;
}
