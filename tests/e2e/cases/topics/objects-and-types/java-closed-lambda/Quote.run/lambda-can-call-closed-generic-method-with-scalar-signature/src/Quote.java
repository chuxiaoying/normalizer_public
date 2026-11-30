interface Pricing { int total(int quantity); }
class Tariff { <T> int quote(int quantity) { return quantity + 2; } }
class Quote {
    static int run(int units) {
        Tariff tariff = new Tariff();
        Pricing price = item -> tariff.quote(item);
        return price.total(units);
    }
}
