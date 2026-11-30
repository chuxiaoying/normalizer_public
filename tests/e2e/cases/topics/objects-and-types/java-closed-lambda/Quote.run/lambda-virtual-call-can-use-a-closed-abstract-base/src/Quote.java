interface Pricing { int total(int quantity); }
abstract class Tariff { abstract int quote(int quantity); }
class Retail extends Tariff { int quote(int quantity) { return quantity + 2; } }
class Quote {
    static int run(int units) {
        Tariff tariff = new Retail();
        Pricing price = item -> tariff.quote(item);
        return price.total(units);
    }
}
