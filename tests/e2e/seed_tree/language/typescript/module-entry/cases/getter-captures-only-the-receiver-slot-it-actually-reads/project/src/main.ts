function scaled(amount: number): number {
    return amount * 2;
}

export const controller = {
    cells: [1, 2],
    rate: 3,

    get base(): number {
        return this.rate;
    },

    get amount(): number {
        return scaled(this.base);
    },

    read(value: number): number {
        return value + this.amount;
    },
} as const;
