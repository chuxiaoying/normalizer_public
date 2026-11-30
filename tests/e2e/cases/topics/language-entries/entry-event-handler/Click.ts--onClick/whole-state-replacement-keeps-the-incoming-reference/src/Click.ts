type Input = { units: number };

/** @N entryState */
const state = { inner: { units: 0 } };

export function onClick(input: Input): void {
    state.inner = input;
}
