package app;
public class Beans {
    private static final QuoteService PRICE = new QuoteService();
    static final QuoteController QUOTE_CONTROLLER = new QuoteController();
    static {
        QUOTE_CONTROLLER.setPrice(PRICE);
    }
}
record QuoteService(int multiplier) {
    int calculate(int units) { return units * multiplier; }
}
class QuoteController {
    private QuoteService price;
    public void setPrice(QuoteService price) { this.price = price; }
    public int quote(int units) { return price.calculate(units); }
}
