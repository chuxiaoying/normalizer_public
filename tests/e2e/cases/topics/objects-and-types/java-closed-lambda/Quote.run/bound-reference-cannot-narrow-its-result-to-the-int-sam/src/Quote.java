interface Pricing { int total(int quantity); }
class Tariff { long quote(int quantity) { return quantity; } }
class Quote {
    static int run(int units) {
        Tariff tariff = new Tariff();
        Pricing price = tariff::quote;
        return price.total(units);
    }
}
