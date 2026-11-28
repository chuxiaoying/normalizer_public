function selectCallback(enabled: boolean): ((arg: string) => number) | null {
    return enabled ? (_arg: string) => 5 : null;
}
export function total(enabled: boolean, text: string): number {
    if (!enabled) return selectCallback(enabled)?.(text.trim()) ?? 2;
    return 7;
}
