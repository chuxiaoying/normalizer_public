interface Pricing { long total(int quantity); }
class Tariff { static long quote(int quantity) { return quantity + 3L; } }
class Quote {
    static long run(int units) {
        Pricing price = quantity -> Tariff.quote(quantity);
        return price.total(units);
    }
}
