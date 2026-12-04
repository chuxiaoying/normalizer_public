class PriceService { int quote(int units) { return units + 7; } }

class Service {
    private PriceService price;
    private PriceService backup;

    void setPrice(PriceService dependency) { price = backup; }

    int quote(int units) { return price.quote(units); }
}

class Beans {
    static final PriceService PRICES = new PriceService();
    static final Service SETTER = new Service();

    static {
        SETTER.setPrice(PRICES);
    }
}
