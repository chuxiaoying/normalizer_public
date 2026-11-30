export function total(
  preferred: boolean, primaryAllowed: boolean, backupAllowed: boolean,
  retained: boolean
): boolean {
  const quote = preferred
    ? { label: "standard", requested: "rush" }
    : { label: "rush", requested: "standard" };
  const allowed = preferred ? primaryAllowed : backupAllowed;
  const refused = preferred ? !primaryAllowed : !backupAllowed;
  if (allowed && refused) {
    return quote.label === quote.requested;
  }
  return retained;
}
