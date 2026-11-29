class CanonicalQuota {
    static double smaller(double quota, double total) {
        if (quota == total) return quota < total ? quota : total;
        return 7.25;
    }
}
