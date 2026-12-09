import normalizer.intrinsics.N;

class Amounts {
    static int bump(int value) { return value + 1; }
}

class Calculator {
    static int summarize(int value) {
        return qualifier().bump(value);
    }

    @N.Nullable
    static Amounts qualifier() {
        long observed = N.currentTimeMillis();
        return null;
    }
}
