interface Reader {
  read(): Promise<number>;
}

/** @N external */
declare const reader: Reader;
/** @N entryState */
const state = { count: 0, recovered: false };

export async function onLoad(): Promise<void> {
  const pending = reader.read();
  try {
    const amount = await pending;
    state.count = amount;
  } catch (error) {
    state.recovered = true;
  }
}
