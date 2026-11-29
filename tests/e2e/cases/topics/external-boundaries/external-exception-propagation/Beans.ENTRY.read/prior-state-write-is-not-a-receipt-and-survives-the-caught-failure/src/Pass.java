import normalizer.intrinsics.N;

class Rejected extends RuntimeException {}
class Source {
    native int remaining(int count) throws Rejected;
}
class Pass {
    @N.External private final Source source;
    @N.EntryState int count;

    Pass(Source source) { this.source = source; }

    int read() {
        count += 1;
        return settled(count);
    }

    private int settled(int updated) {
        try {
            return source.remaining(updated);
        } catch (Rejected ignored) {
            return updated;
        }
    }
}
class Beans {
    static final Pass ENTRY = new Pass(new Source());
}
