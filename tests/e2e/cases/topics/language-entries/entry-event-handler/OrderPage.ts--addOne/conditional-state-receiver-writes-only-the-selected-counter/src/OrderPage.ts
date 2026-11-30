/** @N entryState */
const draft = { units: 0, ready: false };

/** @N entryState */
const reserve = { units: 0, ready: false };

export function addOne(): void {
    (draft.ready
        ? draft

        : reserve).units += 1;
    draft.ready = false;
}
