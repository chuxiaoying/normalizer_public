/** @N external */
declare const audit: {
    record(sequence: number): void;
    record(message: string, rate: number, gate: boolean): void;
}
/** @N external */
declare const notices: { notify(): void }
export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        pending = callback
        audit.record(callback(), deliver ? 0.25 : 0.25, deliver)
    }
    listen(() => { notices.notify(); return "held" })
    if (false) pending!()
}
