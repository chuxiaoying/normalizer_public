function choose(ok: boolean): number {
    const answer: number = 4;
    if (ok) {
        const answer: number = 3;
        return answer;
    }
    return answer;
}
export function total(ok: boolean): number {
    return choose(ok);
}
