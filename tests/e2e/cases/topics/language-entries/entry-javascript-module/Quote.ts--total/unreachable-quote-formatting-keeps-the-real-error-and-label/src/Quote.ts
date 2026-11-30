export function total(
  preferred: boolean, primaryAllowed: boolean, backupAllowed: boolean,
  closed: boolean, proposal: string, baseline: string
): string {
  if (closed) throw new Error("route closed");
  const quote = preferred ? {label: proposal} : {label: "standard"};
  if ((preferred ? primaryAllowed : backupAllowed) &&
      (preferred ? !primaryAllowed : !backupAllowed)) {
    return "quote:" + quote.label;
  }
  return "quote:" + baseline;
}
