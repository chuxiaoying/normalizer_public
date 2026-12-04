interface Pricing { long total(int quantity); }
class Tariff { long quote(int quantity) { return quantity; } }
class Quote {
    static long run(int units) {
        Tariff bulk = new Tariff();
        Tariff retail = new Tariff();
        Pricing price = quantity -> (quantity > 10 ? bulk : retail).quote(quantity);
        return price.total(units);
    }
}
