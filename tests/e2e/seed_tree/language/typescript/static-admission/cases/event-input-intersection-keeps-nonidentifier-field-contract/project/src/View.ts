/** @N entryState */
const view = { total: 0 };

export async function onLoad(input: {"unit price": number} & {quantity: number}): Promise<void> {
    view.total = input["unit price"] + input.quantity;
}
