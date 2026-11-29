class QuoteUnavailable extends Exception {}

interface Quoting {
    default int quote(boolean inStock) throws QuoteUnavailable {
        if (!inStock) throw new QuoteUnavailable();
        return 8;
    }
}

class RetailQuote implements Quoting {}

class Billing {
    static int chargeClosed(boolean inStock) {
        Quoting quoting = new RetailQuote();
        try {
            return quoting.quote(inStock);
        } catch (QuoteUnavailable unavailable) {
            return 2;
        }
    }
}
