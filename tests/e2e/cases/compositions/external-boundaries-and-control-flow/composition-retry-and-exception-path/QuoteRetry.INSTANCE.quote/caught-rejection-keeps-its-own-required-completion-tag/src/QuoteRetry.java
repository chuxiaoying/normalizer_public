import normalizer.intrinsics.N;

class QuoteRetry {
    static final QuoteRetry INSTANCE = new QuoteRetry(new QuotePort());

    @N.External private final QuotePort port;
    QuoteRetry(QuotePort port) { this.port = port; }

    int quote(int accountId, int fallback) {
        try {
            return port.quote(accountId);
        } catch (TransientQuote ex) {
            if (accountId > -fallback) throw new TransientQuote();
            return fallback;
        }
    }
}

class QuotePort {
    native int quote(int accountId) throws TransientQuote, TerminalQuote;
}
class TransientQuote extends RuntimeException {}
class TerminalQuote extends RuntimeException {}
