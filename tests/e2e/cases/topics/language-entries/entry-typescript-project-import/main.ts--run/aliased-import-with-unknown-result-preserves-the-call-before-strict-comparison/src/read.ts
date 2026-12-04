export function read(stop: boolean): unknown {
  if (stop) throw new Error("read");
  return true;
}
