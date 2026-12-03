class RegistrationDenied extends Error {}
/** @N external */
declare const audit: {
/** @N rejects RegistrationDenied */
registered(): void;
/** @N rejects RegistrationDenied */
registered(): void
}
/** @N external */
declare const notices: { notify(): void }

export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        pending = callback
        audit.registered()
    }
    listen(() => { notices.notify(); return "callback-only" })
    if (deliver) pending!()
}
