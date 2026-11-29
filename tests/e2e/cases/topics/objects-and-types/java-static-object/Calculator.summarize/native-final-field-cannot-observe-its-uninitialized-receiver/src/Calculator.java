class Amount {
    final int value;
    Amount(int input) { this.value = this.value + input; }
}
class Calculator {
    static int summarize(int value) {
        return new Amount(value).value;
    }
}
