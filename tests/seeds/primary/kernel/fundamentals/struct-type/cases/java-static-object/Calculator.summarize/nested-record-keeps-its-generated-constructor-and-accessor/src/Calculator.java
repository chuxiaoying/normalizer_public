class Calculator {
    record Tariff(int levy) {}
    static int summarize(boolean priority) {
        Tariff tariff = new Tariff(priority ? 7 : 2);
        return 10 - tariff.levy();
    }
}
