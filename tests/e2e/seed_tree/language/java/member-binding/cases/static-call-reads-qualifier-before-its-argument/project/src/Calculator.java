import normalizer.intrinsics.N;
class Amounts {
    static long bump(long value) { return value + 1; }
}
class Calculator {
    static long summarize() {
        return qualifier().bump(N.currentTimeMillis());
    }

    @N.Nullable
    static Amounts qualifier() {
        long first = N.currentTimeMillis();
        return null;
    }
}
