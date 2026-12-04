/** @N entryState */
const state: {caption: string} = {caption: ""};

export async function onLoad(memo: string | null): Promise<void> {
  state.caption = memo ?? "fallback";
}
