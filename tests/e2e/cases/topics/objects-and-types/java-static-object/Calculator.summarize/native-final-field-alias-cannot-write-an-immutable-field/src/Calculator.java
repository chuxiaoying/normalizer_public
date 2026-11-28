class Calculator {
    static int summarize(int value) {
        Amount original = new Amount(value); Amount alias = original; alias.amount = 1; return original.amount;
    }
}
class Amount { final int amount; Amount(int value) { this.amount = value; } }
