/** @N entryState */
const panel = {ready: false};

export function handle(flag: boolean): void {
    function dispatch(callback?: () => void): void {
        if (flag) {
            if (undefined === callback) return;
        } else {
            if (callback === undefined) return;
        }
        callback();
    }
    dispatch();
    panel.ready = true;
}
