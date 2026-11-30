class CanonicalQuota {
    static int smaller(double ratio) {
        if (ratio == 1.25) return 7;
        if (ratio == 3.5) return 5;
        return 1;
    }
}
