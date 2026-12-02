/** @N entryState */
export const panel = { ready: false };
/** @N external */
declare const audit: { registered(): void }
/** @N external */
declare const notices: { notify(): void }

export function handle(deliver: boolean, requested: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        pending = callback
        audit.registered()
    }
    listen(() => { panel.ready = requested; notices.notify(); return "callback-only" })
    if (deliver) pending!()
}
