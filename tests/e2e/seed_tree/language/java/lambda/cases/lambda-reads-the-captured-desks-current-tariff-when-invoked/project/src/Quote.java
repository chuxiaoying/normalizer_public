interface Fee {
    int apply(int quantity);
}
class Tariff {
    final int surcharge;
    Tariff(int surcharge) { this.surcharge = surcharge; }
    int fee(int quantity) { return quantity + surcharge; }
}
class TariffDesk {
    Tariff current;
    TariffDesk(Tariff current) { this.current = current; }
}
class Quote {
    static int run(boolean includePackaging) {
        TariffDesk desk = new TariffDesk(new Tariff(2));
        Fee pricing = quantity -> desk.current.fee(quantity);
        if (includePackaging) desk.current = new Tariff(7);
        return pricing.apply(3);
    }
}
