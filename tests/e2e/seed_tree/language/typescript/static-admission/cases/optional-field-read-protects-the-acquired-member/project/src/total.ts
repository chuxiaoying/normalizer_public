interface Box { units?: number; }

export function total(data: Box): number {
  return data.units ?? 3;
}
