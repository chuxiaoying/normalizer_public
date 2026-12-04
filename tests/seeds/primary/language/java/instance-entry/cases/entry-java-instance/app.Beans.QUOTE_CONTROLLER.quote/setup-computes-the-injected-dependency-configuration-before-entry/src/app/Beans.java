package app;

final class Beans {
    static final PriceService PRICE = new PriceService();
    static final QuoteController QUOTE_CONTROLLER = new QuoteController();

    static {
        PRICE.serviceUnits = startupUnits(2);
        QUOTE_CONTROLLER.inject(PRICE);
    }

    private static int startupUnits(int base) {
        return base + 1;
    }
}

class PriceService {
    int serviceUnits;

    int quote(boolean bulk) {
        return serviceUnits + (bulk ? 7 : 4);
    }
}

class QuoteController {
    private PriceService price;

    void inject(PriceService price) {
        this.price = price;
    }

    int quote(boolean bulk) {
        return price.quote(bulk);
    }
}
