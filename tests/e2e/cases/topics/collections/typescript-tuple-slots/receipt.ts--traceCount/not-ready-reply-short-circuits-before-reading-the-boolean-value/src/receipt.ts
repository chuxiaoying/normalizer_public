type Reply = { ready: true, value: boolean } | { ready: false, value: string }
type Receipt = [reply: Reply]

function receipt(failed: boolean): Receipt {
    if (failed) return [{ ready: false, value: "offline" }]
    return [{ ready: true, value: true }]
}

export function traceCount(failed: boolean): number {
    const [reply] = receipt(failed)
    return reply?.ready && reply?.value ? 1 : 0
}
