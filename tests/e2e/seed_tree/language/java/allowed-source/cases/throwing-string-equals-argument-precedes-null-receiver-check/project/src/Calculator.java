import normalizer.intrinsics.N;

class Calculator {
    static String read() {
        N.currentTimeMillis();
        throw new IllegalArgumentException();
    }

    static boolean summarize() {
        @N.Nullable String left = null;
        return left.equals(read());
    }
}
