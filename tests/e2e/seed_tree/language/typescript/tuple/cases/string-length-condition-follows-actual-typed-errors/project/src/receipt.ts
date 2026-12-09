type Receipt = [error: string | null | undefined, ...trace: string[]]

function receipt(missing: boolean, detailed: boolean): Receipt {
    if (missing) {
        if (detailed) return [null, "sent", "ack", "settled"]
        return [undefined, "sent", "ack", "settled"]
    }
    if (detailed) return ["😀", "sent", "ack"]
    return ["x", "sent"]
}

export function traceCount(missing: boolean, detailed: boolean): number {
    const [error, ...trace] = receipt(missing, detailed)
    return (error?.length ?? 3) > 1 ? trace.length : 0
}
