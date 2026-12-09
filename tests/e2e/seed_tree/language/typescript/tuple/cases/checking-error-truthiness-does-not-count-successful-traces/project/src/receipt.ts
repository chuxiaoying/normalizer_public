type Reply = { ok: boolean }
type Receipt = [error: string | undefined, result?: Reply, ...trace: string[]]

function receipt(failed: boolean, detailed: boolean): Receipt {
    if (failed) return ["offline", undefined, "sent", "ack"]
    if (detailed) return ["", { ok: true }, "sent", "ack"]
    return [undefined, { ok: true }, "sent"]
}

export function traceCount(failed: boolean, detailed: boolean): number {
    const [error, result, ...trace] = receipt(failed, detailed)
    return error ? trace.length : 0
}
