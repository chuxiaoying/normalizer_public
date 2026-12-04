interface Fee {
    int apply(int quantity);
}
class Tariff {
    int fee(int quantity) { return quantity + 2; }
}
class Quote {
    static int run(boolean includePackaging) {
        Tariff tariff = new Tariff();
        Fee fee = quantity -> tariff.fee(quantity + 1);
        return fee.apply(includePackaging ? 4 : 1);
    }
}
