import normalizer.intrinsics.N;
class Amounts {
    static long bump(long value) { return value + 1; }
}
class Calculator {
    static long summarize() {
        return qualifier().bump(N.currentTimeMillis());
    }

    static Amounts qualifier() {
        long beforeFailure = N.currentTimeMillis();
        throw new IllegalArgumentException();
    }
}
