/** @N entryState */
const panel = {ready: false};

export function handle(): void {
    function argument(): number {
        panel.ready = false;
        return 4;
    }
    function dispatch(callback?: (value: number) => void) {
        if (!callback) return;
        callback(argument());
    }
    dispatch();
    panel.ready = true;
}
