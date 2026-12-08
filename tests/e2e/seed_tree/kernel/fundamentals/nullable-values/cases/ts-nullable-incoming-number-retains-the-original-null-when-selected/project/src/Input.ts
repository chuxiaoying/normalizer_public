export function selected(useExisting: boolean, existing: number | null, fallback: number): number | null {
    return useExisting ? existing : fallback;
}
