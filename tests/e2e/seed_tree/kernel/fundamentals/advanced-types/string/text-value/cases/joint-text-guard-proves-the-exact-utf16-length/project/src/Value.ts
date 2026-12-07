export function count(label: string, enabled: boolean): number {
    return enabled && label === "A🙂" ? label.length : 0;
}
