class CanonicalQuantity {
    static boolean band(int factor, int reserve, int high, int low) {
        int exposure = factor;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        exposure = exposure * exposure + reserve;
        int fee = 11;
        if (exposure > high) fee = 7;
        else if (exposure < low) fee = 9;
        if (fee == 7) return true;
        return true;
    }
}
