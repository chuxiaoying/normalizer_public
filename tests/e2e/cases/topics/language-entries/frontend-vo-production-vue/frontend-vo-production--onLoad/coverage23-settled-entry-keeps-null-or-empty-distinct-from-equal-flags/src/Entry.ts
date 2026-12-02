/** @N entryState */
const state: { message: string | null; agreed: boolean } = { message: null, agreed: false };

export async function onLoad(incoming: string, seen: boolean, expected: boolean): Promise<void> {
  state.message ||= incoming;
  state.agreed = seen === expected;
}
