class Calculator {
    static int summarize(int value) {
        return new Amount(value).read();
    }
}
class Amount { int amount; Amount(int value) { this.amount = value; } } class Other { int read() { return 1; } }
