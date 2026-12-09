interface Reporter {
    send(value: number): Promise<void>;
}

/** @N external */
declare const reporter: Reporter;

function prepare(): number {
    throw "blocked";
}

async function publish(value: number): Promise<void> {
    reporter.send(value);
}

export function onLoad(): void {
    void publish(prepare());
}
