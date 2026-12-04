interface CounterService { read(): Promise<number>; }
/** @N external */
declare const counter: CounterService;
/** @N entryState */
const state = {current: 0, before: 0, after: 0};
export async function onLoad(): Promise<void> {
    const before = state.current;
    const received = await counter.read();
    state.current = received;
    state.before = before;
    state.after = state.current;
}
