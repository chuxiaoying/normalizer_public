/** @N entryState */
const state: {notice: string | null} = {notice: null};

export async function onLoad(): Promise<void> {
  state.notice ??= "fallback";
}
