package app;
import catalog.rates;
class Checkout {
    static int label() { return rates.Price.quote(); }
}
