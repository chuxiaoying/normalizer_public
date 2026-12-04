class PriceService { int quote(int units) { return units + 7; } }

class SelfSetter {
    private PriceService price;

    void setPrice(PriceService price) { price = price; }

    int quote(int units) { return price.quote(units); }
}

class Beans {
    static final PriceService PRICES = new PriceService();
    static final SelfSetter SETTER = new SelfSetter();

    static {
        SETTER.setPrice(PRICES);
    }
}

class Main {
    static final Main INSTANCE = new Main();

    int run(int units) { return Beans.SETTER.quote(units); }
}
