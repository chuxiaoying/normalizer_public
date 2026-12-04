class BaseTariff {
    static int shift(int fee) { return fee + 2; }
}
class Calculator {
    final int amount;
    Calculator(int value) { this.amount = value; }
    int fee() { return amount + 1; }

    static int summarize(int value) {
        Calculator tariff = new Calculator(value);
        return BaseTariff.shift(tariff.fee());
    }
}
