import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(double raw) {
        return (raw > 0) & (N.currentTimeMillis() > 0);
    }
}
