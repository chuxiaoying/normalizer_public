/** @N entryState */
const panel = {ready: false};

export function handle(flag: boolean): void {
    function argument(): number {
        panel.ready = false;
        return 4;
    }
    function dispatch(callback?: (value: number) => void): void {
        if (flag && false) return;
        if (!flag && callback !== undefined) return;
        if (!false) return callback?.(argument());
    }
    dispatch();
    panel.ready = true;
}
