const box = {
    base: 7,
    read(this: {base: number}, value: number): number {
        return this.base + value;
    },
};
export function total(value: number): number {
    const detached = box.read;
    return detached(value);
}
