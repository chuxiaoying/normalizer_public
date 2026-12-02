/** @N external */
declare const observer: { toString(): void }

export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined;
    function listen(observer: () => string) {
        pending = observer;
        observer.toString();
    }
    listen(() => { return "callback-only"; });
    if (deliver) pending!();
}
