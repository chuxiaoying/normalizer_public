interface CounterService {
    read(): Promise<number>;
}
/** @N external */
declare const counter: CounterService;
/** @N entryState */
const state = { first: 0, second: 0 };
export async function onLoad(): Promise<void> {
    const pending = counter.read();
    const first = await pending;
    state.first = first;
    const second = await pending;
    state.second = second;
}
