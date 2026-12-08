export function handle(): void {
    async function dispatch(callback?: () => boolean): Promise<void> {
        if (true) {
            if (undefined !== callback && callback()) {
                return;
            }
        }
        if (false) {
            return;
        } else {
            ;
        }
    }
    dispatch();
}
