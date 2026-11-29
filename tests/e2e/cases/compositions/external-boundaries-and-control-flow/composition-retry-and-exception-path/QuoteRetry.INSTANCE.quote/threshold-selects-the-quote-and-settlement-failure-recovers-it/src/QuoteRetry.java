import normalizer.intrinsics.N;
class QuoteRetry {
    static final QuoteRetry INSTANCE = new QuoteRetry(new Gateway());
    @N.External final Gateway port;
    QuoteRetry(Gateway port) { this.port = port; }

    int quote(int limit, int account) {
        int selected = account >= limit ? port.first(account) : port.other(account);
        try { return port.settle(selected); }
        catch (Busy failure) { return selected; }
    }
}

class Gateway {
    native int first(int value) throws Busy, Refused;
    native int other(int value) throws Busy, Refused;
    native int settle(int value) throws Busy;
}
class Busy extends RuntimeException {}
class Refused extends RuntimeException {}
