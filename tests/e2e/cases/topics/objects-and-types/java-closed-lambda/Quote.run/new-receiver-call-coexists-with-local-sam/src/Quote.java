interface Pricing { int total(int quantity); }
class Tariff { int quote(int quantity) { return quantity; } }
class Quote { static int run(int units) {
    Pricing price = item -> item + 2; return price.total(new Tariff().quote(units));
} }
