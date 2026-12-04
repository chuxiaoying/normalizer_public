export function pair(urgent: boolean, audited: boolean, estimate: number): readonly number[] {
    return urgent ? [1, estimate] : [1, audited ? 9 : 11];
}
