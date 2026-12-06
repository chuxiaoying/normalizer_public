type Input = { label: string | null; read(): number };
/** @N entryState */
const counter = { count: 0 };
export function onClick(input: Input): void {
  counter.count = false ? input.read() : 4;
}
