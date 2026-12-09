type Receipt = [error?: string | boolean];

function receipt(asText: boolean, missing: boolean, explicit: boolean, selected: boolean): Receipt {
  if (asText) return ["offline"];
  if (missing) return [];
  if (explicit) return [undefined];
  return [selected];
}

export function traceCount(asText: boolean, missing: boolean, explicit: boolean): number {
  const [error] = receipt(asText, missing, explicit, false);
  return error !== false ? 0 : 7;
}
