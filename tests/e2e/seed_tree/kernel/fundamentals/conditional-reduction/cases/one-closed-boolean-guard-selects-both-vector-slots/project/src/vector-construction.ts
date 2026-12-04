export function pair(enabled: boolean, ready: boolean, urgent: boolean, price: number, fallback: number): readonly number[] {
    const preferred = enabled && !(ready || urgent);
    return [preferred ? price : fallback, preferred ? 3 : 7];
}
