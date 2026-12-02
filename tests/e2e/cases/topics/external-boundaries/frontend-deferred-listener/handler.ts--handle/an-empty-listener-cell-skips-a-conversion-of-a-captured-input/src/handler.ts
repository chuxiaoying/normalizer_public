/** @N external */
declare const audit: { registered(): void }

export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        if (pending === callback) String(deliver)
        pending = callback
        audit.registered()
    }
    listen(() => { return "done" })
    if (deliver) pending!()
}
