type Reply = { ok: boolean };
type Receipt = [error: string | undefined, result?: Reply, ...trace: string[]];

function receipt(available: boolean): Receipt {
  if (available) return [undefined, { ok: false }, "received", "refused"];
  return ["offline"];
}

export function traceCount(available: boolean): number {
  const [error, result, ...trace] = receipt(available);
  return error === undefined && result ? trace.length : 0;
}
