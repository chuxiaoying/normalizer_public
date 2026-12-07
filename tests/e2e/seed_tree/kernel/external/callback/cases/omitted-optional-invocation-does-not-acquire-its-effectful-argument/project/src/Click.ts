/** @N entryState */
const panel = {ready: false};

interface Audit { measured(): Promise<number> }
/** @N external */
declare const audit: Audit;

export function handle(): void {
    function dispatch(callback?: (value: Promise<number>) => boolean) {
        return callback?.(audit.measured());
    }
    dispatch();
    panel.ready = true;
}
