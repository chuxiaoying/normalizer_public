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
        if (exposure > high) {
            if (exposure < low) return true;
        }
        return true;
    }
}
