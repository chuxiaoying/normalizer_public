export function check(stage: number): number {
    if (stage === 1) throw null;
    if (stage === 2) throw undefined;
    if (stage === 3) throw false;
    if (stage === 4) throw -7;
    return stage;
}
