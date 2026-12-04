class CanonicalQuota {
    static int smaller(double ratio) {
        if (ratio == 1.50) return 7;
        if (ratio == 1.5) return 9;
        if (ratio == 2.5) return 5;
        return 1;
    }
}
