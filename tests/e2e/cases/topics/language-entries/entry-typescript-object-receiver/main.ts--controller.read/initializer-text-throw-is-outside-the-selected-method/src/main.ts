function field(): number {
  throw "bootstrap";
}

export const controller = {
  left: field(),
  read(value: number): number { return this.left + value; },
} as const;
