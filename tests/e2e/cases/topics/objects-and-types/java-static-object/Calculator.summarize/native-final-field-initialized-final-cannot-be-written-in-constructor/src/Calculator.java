class Calculator {
    static int summarize(int value) {
        return new Amount(value).amount;
    }
}
class Amount { final int amount = 7; Amount(int value) { this.amount = value; } }
