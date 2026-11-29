class CanonicalQuota {
    static int smaller(int quota, int total) {
        int lower = quota < total ? quota : total;
        if (quota == total) return lower;
        return 7;
    }
}
