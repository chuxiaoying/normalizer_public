type Reply = { ok: boolean }
type Receipt = [result: Reply | ""]

function receipt(failed: boolean): Receipt {
    if (failed) return [""]
    return [{ ok: true }]
}

export function traceCount(failed: boolean): number {
    const [result] = receipt(failed)
    return result && result?.ok ? 1 : 0
}
