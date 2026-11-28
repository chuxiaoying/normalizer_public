function selectCallback(): (() => string) | null {
    return () => "present";
}
export function total(text: string): string {
    return selectCallback()?.() ?? text.trim();
}
