export function total(preview: boolean, upper: boolean, prefix: string): boolean {
    const fixedTitle = preview ? "pre-A" : "pre-B";
    const assembledTitle = prefix + (upper ? "A" : "B");
    return fixedTitle === assembledTitle;
}
