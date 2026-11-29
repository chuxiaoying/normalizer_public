import normalizer.intrinsics.N;
class Amounts {
    static int bump(int value) { return value + 1; }
}
class Calculator {
    static int summarize(int value) {
        @N.Nullable Amounts receiver = null;
        return receiver.bump(value);
    }
}
