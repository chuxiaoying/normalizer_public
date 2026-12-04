import normalizer.intrinsics.N;
class SecondError extends RuntimeException {}
class Source { native int initial(int code); native int remaining(int code) throws SecondError; }
class Pass {
    @N.External private final Source source;
    Pass(Source source) { this.source = source; }

    int read(int code) {
        int acquired = source.initial(code);
        return settled(acquired);
    }

    private int settled(int acquired) {
        try {
            return source.remaining(acquired);
        } catch (SecondError ignored) {
            return 0;
        }
    }
}
class Beans { static final Pass ENTRY = new Pass(new Source()); }
