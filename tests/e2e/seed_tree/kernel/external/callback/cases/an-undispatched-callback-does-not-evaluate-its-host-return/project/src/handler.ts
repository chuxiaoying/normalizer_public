/** @N external */
declare const audit: { registered(): void }

export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        pending = callback
        audit.registered()
    }
    listen(() => { return String(deliver) })
    if (false) pending!()
}
