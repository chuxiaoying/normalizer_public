function getLabel(ready: boolean, value: string, include: boolean): string | null {
    if (!ready) throw "unavailable";
    return include ? value : null;
}
export function missing(ready: boolean, value: string, include: boolean): number {
    return !getLabel(ready, value, include) ? 1 : 1;
}
