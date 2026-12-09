type Reply = { ok: boolean }
type Receipt = [error: string | boolean, result?: Reply, ...trace: string[]]

function receipt(failed: boolean, detailed: boolean, undefined: boolean): Receipt {
    if (failed) return ["offline"]
    if (detailed) return [undefined, { ok: true }, "sent", "ack"]
    return [undefined, { ok: true }]
}

export function traceCount(failed: boolean, detailed: boolean): number {
    const [error, result, ...trace] = receipt(failed, detailed, true)
    return error === true && result?.ok ? trace.length : 0
}
