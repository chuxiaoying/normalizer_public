/** @N entryState */
const routing = {usePrimary: false};
/** @N entryState */
const primary = {amount: 0};
/** @N entryState */
const secondary = {amount: 0};

/** @N componentProp QuoteCard#main.amount */
export function amount(): number {
    return routing.usePrimary ? primary.amount : secondary.amount;
}
