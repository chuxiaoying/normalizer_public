class Amount {
    final int value;
    Amount(int input) { this.value = input + 2; }
}
class Calculator {
    static int summarize(int value) {
        return new Amount(value).value;
    }
}
