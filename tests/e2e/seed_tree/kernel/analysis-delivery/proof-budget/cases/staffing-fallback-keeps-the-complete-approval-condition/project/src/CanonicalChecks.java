class CanonicalChecks {
    static boolean approved(
            boolean a00, boolean a01, boolean a02, boolean a03, boolean a04,
            boolean a05, boolean a06, boolean a07, boolean a08, boolean a09,
            boolean a10, boolean a11, boolean a12, boolean a13, boolean a14,
            boolean z00, boolean z01, boolean z02, boolean z03, boolean z04,
            boolean z05, boolean z06, boolean z07, boolean z08, boolean z09,
            boolean z10, boolean z11, boolean z12, boolean z13, boolean z14,
            boolean leadA, boolean leadB, boolean leadC) {
        boolean covered = (a00 || z00)
                && (a01 || z01)
                && (a02 || z02)
                && (a03 || z03)
                && (a04 || z04)
                && (a05 || z05)
                && (a06 || z06)
                && (a07 || z07)
                && (a08 || z08)
                && (a09 || z09)
                && (a10 || z10)
                && (a11 || z11)
                && (a12 || z12)
                && (a13 || z13)
                && (a14 || z14)
                && (leadA || leadB)
                && (leadA || leadC)
                && (leadB || leadC);
        boolean staffed = (leadA && leadB) || (leadA && leadC) || (leadB && leadC);
        return covered ? (staffed ? true : false) : false;
    }
}
