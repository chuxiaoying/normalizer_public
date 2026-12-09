type Reply = { ok: number }
type Receipt = [error: string | undefined, result?: Reply, ...trace: string[]]

function receipt(failed: boolean, detailed: boolean): Receipt {
    if (failed) return ["offline"]
    if (detailed) return [undefined, { ok: 3 }, "sent", "ack"]
    return [undefined, { ok: 0 }, "queued"]
}

export function traceCount(failed: boolean, detailed: boolean): number {
    const [error, result, ...trace] = receipt(failed, detailed)
    return error === undefined && result?.ok ? trace.length : 0
}
