import normalizer.intrinsics.N;

interface Helpers {
    static int shift(int value) {
        long now = N.currentTimeMillis();
        return value + 2;
    }
}

class Calculator {
    static int summarize(int value) {
        return Helpers.shift(value);
    }
}
