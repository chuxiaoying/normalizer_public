import normalizer.intrinsics.N;

class Amount {
    @N.Nullable String label = null;
}

class Calculator {
    static int summarize() {
        return new Amount().label == null ? 1 : 0;
    }
}
