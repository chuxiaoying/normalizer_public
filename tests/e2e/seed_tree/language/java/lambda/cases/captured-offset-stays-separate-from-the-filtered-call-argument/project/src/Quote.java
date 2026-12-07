import normalizer.intrinsics.N;

interface Adjustment { int apply(int measured); }

class Quote {
    static int run(int[] values, int offset, int lower) {
        int measured;
        /* @normalizer-ir measured = count from [0, N.length(values)) as i where values[i] > lower */
        Adjustment adjust = value -> value + offset;
        return adjust.apply(measured);
    }
}
