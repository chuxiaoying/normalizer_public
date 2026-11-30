interface Pricing { int total(int quantity); }
class Tariff { int quote(int quantity) { return quantity + 1; } }
class Discount { int quote(int quantity) { return quantity + 2; } }
class Quote {
    static int run(int units) {
        Tariff tariff = new Tariff();
        Discount discount = new Discount();
        Pricing price = tariff::quote;
        Pricing discounted = discount::quote;
        price = discounted;
        return price.total(units);
    }
}
