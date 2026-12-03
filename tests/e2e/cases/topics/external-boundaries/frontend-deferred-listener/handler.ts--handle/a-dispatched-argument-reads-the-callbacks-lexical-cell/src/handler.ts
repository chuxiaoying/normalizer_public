/** @N external */
declare const audit: { registered(): void; record(label: string): void }
export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        audit.registered()
        callback()
        pending = callback
    }
    listen(() => { audit.record(deliver ? pending!() : "idle"); return "ok" })
    if (false) pending!()
}
