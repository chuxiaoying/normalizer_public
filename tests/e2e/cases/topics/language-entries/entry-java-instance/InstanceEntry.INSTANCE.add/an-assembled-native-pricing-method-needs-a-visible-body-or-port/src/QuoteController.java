class PriceService {
    native int quote(int units);
}
class QuoteController {
    private PriceService price;
    void setPrice(PriceService price) { this.price = price; }
    public int quote(int units) { return price.quote(units); }
}
