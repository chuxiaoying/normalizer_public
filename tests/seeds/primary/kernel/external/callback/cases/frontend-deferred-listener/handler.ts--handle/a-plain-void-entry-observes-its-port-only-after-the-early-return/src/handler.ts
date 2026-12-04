interface Audit { record(): void }
/** @N external */
declare const audit: Audit
export function handle(stop: boolean): void {
    if (stop) return
    audit.record()
}
