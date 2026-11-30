import * as N from "@normalizer/stdlib";

export function normalized(
  primary: boolean, primaryReady: boolean, backupReady: boolean,
  label: string, fallback: string
): string {
  const quote = primary ? {label: label} : {label: "standard"};
  if ((primary ? primaryReady : backupReady) &&
      (primary ? !primaryReady : !backupReady)) {
    return N.defaultIfBlank(label, quote.label);
  }
  return fallback;
}
