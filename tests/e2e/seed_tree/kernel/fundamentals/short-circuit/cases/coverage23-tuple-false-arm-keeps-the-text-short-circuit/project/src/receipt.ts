type Reply = { ready: boolean };
type Receipt = [Reply | ""];

function receipt(found: boolean, confirmed: boolean): Receipt {
    if (found) return [{ready: true}];
    if (confirmed) return [""];
    return [{ready: false}];
}

export function traceCount(found: boolean, confirmed: boolean): number {
    const [result] = receipt(found, confirmed);
    return result && result.ready ? 17 : 4;
}
