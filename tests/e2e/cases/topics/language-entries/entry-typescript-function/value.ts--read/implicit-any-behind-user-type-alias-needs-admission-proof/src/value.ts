type Box<T> = { value: T };
declare const defaults: Box<ReturnType<typeof JSON.parse>>;
export function read(): number { return 3; }
