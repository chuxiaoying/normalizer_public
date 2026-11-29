package app;

class QuoteController {
    private final int serviceUnits;
    QuoteController(int serviceUnits) { this.serviceUnits = serviceUnits; }
    int quote(boolean bulk) { return (bulk ? 7 : 4) + serviceUnits; }
}
class Beans {
    static final QuoteController QUOTE_CONTROLLER = new QuoteController(5);
}
