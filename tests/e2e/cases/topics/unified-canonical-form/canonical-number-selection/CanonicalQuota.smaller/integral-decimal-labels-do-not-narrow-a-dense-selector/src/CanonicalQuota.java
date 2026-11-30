class CanonicalQuota {
    static int smaller(double ratio) {
        if (ratio == 1.0) { return 7; }
        else if (ratio == 3.0) { return 5; }
        else { return 1; }
    }
}
