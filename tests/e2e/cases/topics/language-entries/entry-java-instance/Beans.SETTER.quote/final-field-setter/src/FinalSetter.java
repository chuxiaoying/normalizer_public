class PriceService { int quote(int units) { return units + 7; } }

class Service {
    private final PriceService price;

    void setPrice(PriceService dependency) { price = dependency; }

    int quote(int units) { return price.quote(units); }
}

class Beans {
    static final PriceService PRICES = new PriceService();
    static final Service SETTER = new Service();

    static {
        SETTER.setPrice(PRICES);
    }
}
