type Receipt = [adjustment: number, reply: { weight: number }]

function receipt(adjusted: boolean): Receipt {
    if (adjusted) return [-0.5, { weight: 0 }]
    return [0, { weight: -0.25 }]
}

export function traceCount(adjusted: boolean): number {
    const [adjustment, reply] = receipt(adjusted)
    return adjustment ? (reply.weight ? 0 : 8) : (reply.weight ? 2 : 0)
}
