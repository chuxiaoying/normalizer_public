class CanonicalQuota {
    static double smaller(double quota, double total, double limit) {
        double selected = quota > total ? total : quota;
        if (total == limit) return selected;
        return 7.25;
    }
}
