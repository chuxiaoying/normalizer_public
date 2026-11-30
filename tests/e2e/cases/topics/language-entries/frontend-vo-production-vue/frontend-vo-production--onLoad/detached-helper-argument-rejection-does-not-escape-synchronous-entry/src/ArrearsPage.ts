interface Reporter {
  send(value: number): Promise<void>;
}
/** @N external */
declare const reporter: Reporter;

function prepare(): number {
  throw "blocked";
}

async function publish(): Promise<void> {
  await reporter.send(prepare());
}

export function onLoad(): void {
  void publish();
}
