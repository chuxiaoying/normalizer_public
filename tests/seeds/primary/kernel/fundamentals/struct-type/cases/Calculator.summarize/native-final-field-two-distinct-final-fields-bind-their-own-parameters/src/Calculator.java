class Calculator {
    static int summarize(int value) {
        Amount holder = new Amount(value, 3); return holder.total();
    }
}
class Amount { final int first; final int second; Amount(int a, int b) { this.first = a; second = b; } int total() { return first + second; } }
