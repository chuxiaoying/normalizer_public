class CanonicalQuantity {
    static boolean band(int factor, int reserve, int high, int low, boolean authorized) {
        int exposure = factor;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        exposure = exposure * exposure - reserve;
        if (exposure > high) {
            if (exposure < low) return authorized;
        }
        return authorized;
    }
}
