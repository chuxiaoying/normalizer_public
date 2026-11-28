export const controller = {
    base: 7,
    read(value: number): number {
        const getBase = () => this.base;
        return getBase() + value;
    },
} as const;
