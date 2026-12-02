import * as N from "@normalizer/stdlib";
export function normalized(raw:string|null, fallback:string):string {
  const box = {text: N.defaultIfBlank(raw, fallback)};
  return box.toString();
}
