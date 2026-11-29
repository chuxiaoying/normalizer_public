import normalizer.intrinsics.N;

class Unavailable extends RuntimeException {}
class Source { native int read(int code) throws Unavailable; }
class Pass {
    @N.External private final Source source;
    Pass(Source source) { this.source = source; }

    int read(int code, boolean activation, boolean approved) {
        int amount = source.read(code);
        if (activation && approved) return amount;
        return 0;
    }
}
class Beans { static final Pass ENTRY = new Pass(new Source()); }
