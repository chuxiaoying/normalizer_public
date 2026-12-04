class PriceService {
    int quote(int units) { return units + 7; }
}

class RebateService {
    int quote(int units) { return units + 2; }
}

class QuoteController {
    private PriceService price;
    private RebateService rebate;

    void setPrice(PriceService dependency) { price = dependency; }
    void setRebate(RebateService dependency) { rebate = dependency; }

    int quote(int units) {
        return price.quote(units) - rebate.quote(units);
    }
}
