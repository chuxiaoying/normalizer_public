class CanonicalQuota {
    static int smaller(int quota, int demand, int fallback) {
        return quota > 0 ? (quota > demand ? demand + 0 : quota) : fallback;
    }
}
