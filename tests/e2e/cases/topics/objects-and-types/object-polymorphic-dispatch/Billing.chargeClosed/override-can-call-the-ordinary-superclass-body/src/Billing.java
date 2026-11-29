class BaseQuote {
    int quote(int units) {
        return units + 4;
    }
}

class RetailQuote extends BaseQuote {
    int quote(int units) {
        return super.quote(units) + 3;
    }
}

class Billing {
    static int chargeClosed(boolean bulk) {
        BaseQuote quote = new RetailQuote();
        return quote.quote(bulk ? 7 : 2);
    }
}
