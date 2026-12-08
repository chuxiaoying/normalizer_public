export function handle(deliver: boolean): void {
    function dispatch(callback?: () => void) {
        if (deliver && callback !== undefined) callback()
    }
    dispatch()
}
