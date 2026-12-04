interface Model { [key: string]: ReadonlyArray<ReturnType<typeof JSON.parse>>; }
declare const defaults: Model;
export function read(): number { return 3; }
