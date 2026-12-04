export const external = 3 as const;
export const controller = {
  base: 7,
  read(value: number): number { return this.base + value; }
} as const;
