interface FareApproval {
    approve(charges: readonly number[]): boolean;
}

export function choose($weekend: boolean, weekdayFare: number, weekendFare: number, approval: FareApproval): boolean {
    const charges: readonly number[] = [
        $weekend ? weekendFare : weekdayFare,
        $weekend ? 0 : 2
    ];
    return approval.approve(charges);
}
