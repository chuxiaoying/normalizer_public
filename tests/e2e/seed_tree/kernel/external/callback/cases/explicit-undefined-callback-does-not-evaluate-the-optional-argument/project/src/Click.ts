/** @N entryState */
const panel = {ready: false};

export function handle(): void {
    function argument(): number {
        panel.ready = false;
        return 4;
    }
    function dispatch(callback?: (value: number) => void) {
        callback?.(argument());
    }
    dispatch(undefined);
    panel.ready = true;
}
