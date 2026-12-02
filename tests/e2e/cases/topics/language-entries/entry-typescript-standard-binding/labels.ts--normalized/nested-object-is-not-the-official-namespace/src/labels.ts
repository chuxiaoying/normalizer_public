import * as N from "@normalizer/stdlib";
export function normalized(raw:string|null, fallback:string):string {
  const local = { fmt: { message: fallback } };
  return local.fmt.message.toUpperCase();
}
