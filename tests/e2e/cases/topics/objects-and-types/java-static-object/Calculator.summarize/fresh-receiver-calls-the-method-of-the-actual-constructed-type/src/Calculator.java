class Calculator {
    static int summarize(int value) {
        return new Amount(value).read();
    }
}
class Amount { final int amount; Amount(int value) { this.amount = value; } int read() { return amount; } }
