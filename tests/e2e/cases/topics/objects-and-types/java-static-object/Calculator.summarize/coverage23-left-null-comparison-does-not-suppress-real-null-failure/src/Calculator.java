import normalizer.intrinsics.N;
class Amount { int units; }
class Calculator {
    static int summarize(@N.Nullable Amount amount) {
        if (null == amount) return amount.units;
        return 31;
    }
}
