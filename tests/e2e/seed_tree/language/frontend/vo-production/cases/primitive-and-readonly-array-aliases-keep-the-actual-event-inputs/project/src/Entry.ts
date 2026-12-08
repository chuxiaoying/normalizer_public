/** @N entryState */
const state = {count: 0};

type Count = number;
type Amounts = ReadonlyArray<Count>;

export function onLoad(base: Count, values: Amounts): void {
    state.count = base + values.length;
}
