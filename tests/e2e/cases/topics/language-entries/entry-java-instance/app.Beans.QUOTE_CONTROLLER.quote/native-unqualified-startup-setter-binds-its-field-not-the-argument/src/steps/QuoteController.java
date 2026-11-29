package steps;

public class QuoteController {
    private QuoteService price;

    public void setPrice(QuoteService dependency) {
        price = dependency;
    }

    public int quote(int units) {
        return price.calculate(units);
    }
}
