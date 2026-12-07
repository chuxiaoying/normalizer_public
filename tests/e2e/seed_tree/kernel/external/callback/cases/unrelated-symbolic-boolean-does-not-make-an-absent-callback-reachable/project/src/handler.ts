export function handle(flag: boolean): void {
    function dispatch(callback?: () => boolean) {
        if (flag && callback !== undefined && callback()) {
            return;
        }
        if (flag || (callback !== undefined && callback())) {
            ;
        } else {
            ;
        }
    }
    dispatch();
}
