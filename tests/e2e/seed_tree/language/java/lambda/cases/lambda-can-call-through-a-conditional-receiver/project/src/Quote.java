interface Pricing { long total(int quantity); }
class Tariff {
    private final int tier;

    Tariff(int tier) { this.tier = tier; }

    long quote(int quantity) { return tier; }
}
class Quote {
    static long run(int units) {
        Tariff bulk = new Tariff(3);
        Tariff retail = new Tariff(1);
        Pricing price = quantity -> (quantity > 10 ? bulk : retail).quote(quantity);
        return price.total(units);
    }
}
