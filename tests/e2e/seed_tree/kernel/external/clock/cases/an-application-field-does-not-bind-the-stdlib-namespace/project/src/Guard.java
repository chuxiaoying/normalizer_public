import normalizer.intrinsics.N;

class LocalDetector {
    boolean currentTimeMillis(int amount) { return amount > 5; }
}

class Guard {
    static final LocalDetector N = new LocalDetector();

    static boolean allowed(int amount) {
        return N.currentTimeMillis(amount);
    }
}
