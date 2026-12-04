function selected(failed: boolean): number {
  if (failed) throw new Error("first");
  return 7;
}

function stop(): number {
  throw new TypeError("stop");
}

export function pair(failed: boolean): readonly number[] {
  return [selected(failed), stop()];
}
