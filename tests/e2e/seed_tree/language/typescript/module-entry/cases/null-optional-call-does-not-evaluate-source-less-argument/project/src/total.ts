function selectCallback(): ((arg: string) => number) | null {
    return null;
}
export function total(text: string): number {
    return selectCallback()?.(text.trim()) ?? 2;
}
