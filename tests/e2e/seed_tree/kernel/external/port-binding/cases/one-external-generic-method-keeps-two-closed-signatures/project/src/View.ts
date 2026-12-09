interface Service {
  read<T>(value: T): Promise<T>;
}

/** @N external */
declare const service: Service;

export async function onLoad(): Promise<void> {
  const amount = await service.read<number>(3);
  const label = await service.read<string>("label");
}
