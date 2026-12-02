function select(accept: boolean, invert: boolean): ((label: string) => string) | null {
    return accept ? (invert ? (label: string) => "priority:" + label : (label: string) => label) : null;
}
export function total(accept: boolean, invert: boolean, label: string): string {
    return select(accept, invert)?.(label.trim()) ?? "skipped";
}
