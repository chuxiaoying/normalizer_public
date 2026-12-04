interface Reader {
    int get();
}
class Receiver {
    private final int score;
    Receiver(int score) { this.score = score; }
    int read() { return score; }
}
class Quote {
    static int run(int input) {
        return readOrFallback(true, input) + readOrFallback(false, input);
    }
    static int readOrFallback(boolean useFallback, int input) {
        @normalizer.intrinsics.N.Nullable Receiver receiver =
            useFallback ? null : new Receiver(input);
        Reader reader = () -> receiver.read();
        if (receiver == null) return 3;
        return reader.get();
    }
}
