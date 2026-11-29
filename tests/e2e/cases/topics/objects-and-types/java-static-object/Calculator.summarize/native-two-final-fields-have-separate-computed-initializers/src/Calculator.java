class Amount {
    final int left;
    final int right;
    Amount(int input) {
        left = input + 1;
        right = input + 1;
    }
}
class Calculator {
    static int summarize(int value) {
        Amount result = new Amount(value);
        return result.left == result.right ? result.left * 2 : -1;
    }
}
