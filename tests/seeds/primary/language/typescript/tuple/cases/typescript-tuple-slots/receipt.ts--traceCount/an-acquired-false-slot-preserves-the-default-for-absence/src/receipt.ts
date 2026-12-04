type Receipt = [available?: boolean]

function receipt(provided: boolean, undefined: boolean): Receipt {
    if (provided) return [undefined]
    return []
}

export function traceCount(provided: boolean): number {
    const [available = "fallback"] = receipt(provided, false)
    return available ? 8 : 2
}
