class PriceService {
    int quote(int units) { return units * 2; }
}
class QuoteController {
    private PriceService price;
    void setPrice(PriceService replacement) { price = replacement; }
    public int quote(int units) { setPrice(new PriceService()); return price.quote(units); }
}
