import normalizer.intrinsics.N;

class Unavailable extends RuntimeException {}
class Request { boolean confirmed; int code; }
class Source { native int read(int code) throws Unavailable; }
class Pass {
    @N.External private final Source source;
    Pass(Source source) { this.source = source; }

    int read(Request request) {
        int amount = source.read(request.code);
        if (request.confirmed) return amount;
        return 0;
    }
}
class Beans { static final Pass ENTRY = new Pass(new Source()); }
