class ReadUnavailable extends Error {}

interface Service {
  /**
   * @N rejects ReadUnavailable
   * @N rejects ReadUnavailable
   */
  read(): Promise<number>;
}

/** @N external */
declare const service: Service;

export async function onLoad(): Promise<void> {
  await service.read();
}
