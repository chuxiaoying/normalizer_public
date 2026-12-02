/** @N external */
declare const audit: { registered(): void; record(message: string, label: string): void }
export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) { audit.registered() }
    listen(() => { return "done" })
    if (deliver) audit.record(pending!(), String(deliver))
}
