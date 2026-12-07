export function handle(): void {
    function dispatch(callback?: () => boolean) {
        if (callback !== undefined && callback()) {
            return;
        }
    }
    dispatch();
}
