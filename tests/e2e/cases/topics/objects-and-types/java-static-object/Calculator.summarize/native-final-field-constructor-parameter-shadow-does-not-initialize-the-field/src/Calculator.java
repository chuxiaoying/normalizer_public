class Calculator {
    static int summarize(int value) {
        return new Amount(value).amount;
    }
}
class Amount { final int amount; Amount(int amount) { amount = amount; } }
