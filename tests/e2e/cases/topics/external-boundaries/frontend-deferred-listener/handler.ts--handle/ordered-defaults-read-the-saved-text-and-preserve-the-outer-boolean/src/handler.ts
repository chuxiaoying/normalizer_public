/** @N external */
declare const audit: { record(label: string, fraction: number): void }
/** @N external */
declare const notices: { notify(label: string, flag: boolean): void }
export function handle(listener_default_0: boolean): void {
    const listener_cell_0 = "held", fraction = 0.5
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        pending = callback
        audit.record(listener_cell_0, fraction)
    }
    listen((first = listener_cell_0, second = first) => {
        notices.notify(second, listener_default_0)
        return second
    })
    pending!()
}
