interface CounterService {
    left(): Promise<number>;
    right(): Promise<number>;
}
/** @N external */
declare const counter: CounterService;
/** @N entryState */
const state = {left: 0, right: 0};
export async function onLoad(): Promise<void> {
    const left = counter.left();
    const right = counter.right();
    const second = await right;
    state.right = second;
    const first = await left;
    state.left = first;
}
