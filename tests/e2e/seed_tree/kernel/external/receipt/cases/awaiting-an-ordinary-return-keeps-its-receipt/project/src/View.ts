type Receipt = { count: number };

interface Port {
  read(): Receipt;
}

/** @N external */
declare const port: Port;

/** @N entryState */
const state = { count: 0 };

export async function onLoad(): Promise<void> {
  const receipt = await port.read();
  state.count = receipt.count;
}
