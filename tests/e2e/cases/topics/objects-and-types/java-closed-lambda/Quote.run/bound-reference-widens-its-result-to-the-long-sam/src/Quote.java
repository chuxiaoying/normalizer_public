interface Pricing { long total(int quantity); }
class Tariff { int quote(int quantity) { return quantity; } }
class Quote {
    static long run(int units) {
        Tariff tariff = new Tariff();
        Pricing price = tariff::quote;
        return price.total(units);
    }
}
