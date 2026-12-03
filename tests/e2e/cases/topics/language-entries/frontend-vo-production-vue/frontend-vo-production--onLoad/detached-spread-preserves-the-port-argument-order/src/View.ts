interface Writer {
  send(first: number, second: number, third: number): Promise<void>;
}

/** @N external */
declare const writer: Writer;
/** @N entryState */
const state = { sent: false };

async function publish(): Promise<void> {
  await writer.send(...([9, ...([2, 5] as const)] as const));
}

export function onLoad(): void {
  void publish();
  state.sent = true;
}
