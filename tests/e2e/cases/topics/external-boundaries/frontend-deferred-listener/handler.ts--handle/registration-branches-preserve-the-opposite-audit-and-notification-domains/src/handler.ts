/** @N external */
declare const audit: { registered(): void }
/** @N external */
declare const notices: { notify(): void }

export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        if (deliver !== true) audit.registered()
        else pending = callback
    }
    listen(() => { notices.notify(); return "callback-only" })
    if (deliver) pending!()
}
