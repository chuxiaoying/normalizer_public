class CanonicalQuota {
    static int smaller(int quota, int demand, int reported, int fallback) {
        return quota == reported ? (quota > demand ? demand + 0 : quota) : fallback;
    }
}
