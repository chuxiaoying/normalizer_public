type Closed = { value: number } | ReadonlyArray<ReturnType<typeof JSON.parse>>;
declare const defaults: Closed;
export function read(): number { return 3; }
