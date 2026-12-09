class CanonicalQuota {
    static int smaller(int quota, int total) {
        if (quota > total) return total;
        return quota;
    }
}
