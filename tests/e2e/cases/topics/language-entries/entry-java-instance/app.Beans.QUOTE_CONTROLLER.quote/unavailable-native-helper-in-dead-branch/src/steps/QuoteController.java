package steps;

public class QuoteController {
    private QuoteService price;

    public void setPrice(QuoteService price) {
        this.price = price;
    }

    private native int unavailableQuote(int units);

    public int quote(int units) {
        if (false) {
            return this.unavailableQuote(units);
        }
        return price.calculate(units);
    }
}
