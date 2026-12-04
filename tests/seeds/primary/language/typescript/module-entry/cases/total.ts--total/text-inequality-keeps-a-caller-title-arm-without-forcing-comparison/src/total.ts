export function total(useCallerTitle: boolean, title: string): boolean {
    const selected = useCallerTitle ? title : "draft";
    return selected !== "published";
}
