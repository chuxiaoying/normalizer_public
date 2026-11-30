type Stats = {
  readonly values: number[];
};

interface Reporter {
  send(values: number[]): Promise<void>;
}

/** @N external */
declare const reporter: Reporter;

export async function onLoad(input: Stats): Promise<void> {
  const receipt = await reporter.send(input.values);
}
