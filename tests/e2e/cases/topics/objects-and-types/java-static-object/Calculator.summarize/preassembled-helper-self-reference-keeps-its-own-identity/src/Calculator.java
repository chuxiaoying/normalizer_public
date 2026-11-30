class Tariff {
    static final Tariff RETAIL = new Tariff();
    private Tariff selected() { return this; }
    int quote(int units) { return selected() == this ? units * 2 : units; }
}
class Calculator {
    static int summarize(int units) { return Tariff.RETAIL.quote(units); }
}
