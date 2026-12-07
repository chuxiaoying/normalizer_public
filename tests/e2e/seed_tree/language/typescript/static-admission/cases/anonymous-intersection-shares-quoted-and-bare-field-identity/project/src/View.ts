/** @N entryState */
const view = {total: 0};
export async function onLoad(value: {"qty": number} & {qty: number; surcharge: number}): Promise<void> {
    view.total = value["qty"] + value.surcharge;
}
