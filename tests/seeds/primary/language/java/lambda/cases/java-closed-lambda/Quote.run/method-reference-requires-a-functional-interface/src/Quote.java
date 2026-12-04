interface Pricing {
    int total(int quantity);
    int surcharge(int quantity);
}
class Tariff { int quote(int quantity) { return quantity; } }
class Quote { static int run(int units) {
    Tariff tariff = new Tariff();
    Pricing price = tariff::quote;
    return price.total(units);
} }
