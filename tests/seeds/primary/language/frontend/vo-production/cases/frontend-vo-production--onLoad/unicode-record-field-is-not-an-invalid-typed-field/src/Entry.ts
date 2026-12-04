type Input = { 数量: number };
/** @N entryState */
const state = { count: 0 };
export function onLoad(input: Input): void { state.count = input.数量 + 1; }
