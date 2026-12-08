/** @N entryState */
const view = {count: 0};

interface CounterClient {
  /** @N rejects */
  count(): Promise<number>;
}

/** @N external */
declare const service: CounterClient;

export async function onLoad(): Promise<void> {
  const count = await service.count();
  view.count = count;
}
