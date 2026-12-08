export function handle(flag: boolean): void {
    function dispatch(callback?: () => boolean) {
        if (true && undefined === callback) {
            ;
        } else if (callback !== undefined && callback()) {
            return;
        }
        if (false || flag) {
            ;
        } else if (undefined !== callback && callback()) {
            return;
        }
    }
    dispatch();
}
