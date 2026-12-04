export const controller = {
  base: 7,
  async read(value: number): Promise<number> { return this.base + value; }
} as const;
