export const controller = {
  get base(): number { return 7; },
  read(value: number): number { return this.base + value; }
} as const;
