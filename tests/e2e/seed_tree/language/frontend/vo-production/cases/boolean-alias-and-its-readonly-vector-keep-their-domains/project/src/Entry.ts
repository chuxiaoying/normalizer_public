/** @N entryState */
const panel = {ready: false, amount: 0};

type Flag = boolean;
type Flags = ReadonlyArray<Flag>;

export function onLoad(enabled: Flag, flags: Flags): void {
    panel.ready = enabled;
    panel.amount = flags.length;
}
