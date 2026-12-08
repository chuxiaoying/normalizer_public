export function run(ready: boolean, empty: boolean): boolean {
    const source: string | null = ready ? "ready" : empty ? null : "waiting";
    return source === "ready";
}
