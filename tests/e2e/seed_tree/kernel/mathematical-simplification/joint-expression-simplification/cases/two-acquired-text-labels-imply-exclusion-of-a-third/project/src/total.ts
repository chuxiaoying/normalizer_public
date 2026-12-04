export function total(status: string): boolean {
    const notClosed = status !== "closed";
    const open = status === "open";
    const inProgress = status === "in-progress";
    return (open || inProgress) && notClosed;
}
