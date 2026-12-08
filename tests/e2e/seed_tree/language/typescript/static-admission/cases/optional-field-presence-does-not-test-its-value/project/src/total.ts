interface Box { units?: number; }

export function total(data: Box): boolean {
  return "units" in data;
}
