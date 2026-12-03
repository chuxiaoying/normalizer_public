interface Service {
  read(value: number): Promise<number>;
  read(label: string): Promise<string>;
}

/** @N external */
declare const service: Service;

export async function onLoad(): Promise<void> {
  const amount = await service.read(3);
  const label = await service.read("label");
}
