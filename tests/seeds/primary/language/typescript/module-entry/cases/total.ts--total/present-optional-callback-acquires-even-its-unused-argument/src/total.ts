function selectCallback(): ((arg: string) => number) | null {
    return (_arg: string) => 7;
}
export function total(text: string): number {
    return selectCallback()?.(text.trim()) ?? 2;
}
