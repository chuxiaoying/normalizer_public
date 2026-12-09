class Calculator {
    static int summarize(int value) {
        return new Amount(value, 3).difference();
    }
}
class Amount { final int left; final int right; Amount(int a, int b) { left = a; this.right = b; } int difference() { return left - right; } }
