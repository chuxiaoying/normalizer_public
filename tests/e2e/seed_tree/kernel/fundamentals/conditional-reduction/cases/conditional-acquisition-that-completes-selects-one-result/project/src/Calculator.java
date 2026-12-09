import normalizer.intrinsics.N;

class Calculator {
    static boolean decide(boolean enabled) {
        N.currentTimeMillis();
        return enabled;
    }
    static int summarize(boolean enabled) {
        return decide(enabled) ? 3 : 4;
    }
}
