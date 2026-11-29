import normalizer.intrinsics.N;
class QuoteRetry {
    static final QuoteRetry INSTANCE = new QuoteRetry(new Gateway());
    @N.External final Gateway port;
    QuoteRetry(Gateway port) { this.port = port; }

    int quote(boolean primary, int account) {
        int selected = 0;
        if (primary) {
            selected = port.first(account);
        } else {
            selected = port.other(account);
        }
        return port.settle(selected);
    }
}

class Gateway {
    native int first(int value) throws Busy;
    native int other(int value) throws Refused;
    native int settle(int value) throws Busy;
}
class Busy extends RuntimeException {}
class Refused extends RuntimeException {}
