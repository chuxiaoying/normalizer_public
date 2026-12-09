type Receipt = [label?: string | null | undefined];

function receipt(provided: boolean, undefinedSlot: boolean): Receipt {
  if (!provided) return [];
  if (undefinedSlot) return [undefined];
  return [null];
}

export function traceCount(provided: boolean, undefinedSlot: boolean): number {
  const [label = "fallback"] = receipt(provided, undefinedSlot);
  return label ? 8 : 2;
}
