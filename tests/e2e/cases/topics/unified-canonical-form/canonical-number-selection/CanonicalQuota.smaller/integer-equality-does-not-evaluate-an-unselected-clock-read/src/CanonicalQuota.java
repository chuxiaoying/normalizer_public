import normalizer.intrinsics.N;

class CanonicalQuota {
    static long smaller(long quota, long total) {
        if (quota == total) return quota < total ? N.currentTimeMillis() : total;
        return 7;
    }
}
