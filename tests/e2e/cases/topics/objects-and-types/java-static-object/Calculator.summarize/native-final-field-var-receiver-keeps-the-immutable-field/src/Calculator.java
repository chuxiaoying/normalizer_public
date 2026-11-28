class Calculator {
    static int summarize(int value) {
        var holder = new Amount(value); return holder.amount;
    }
}
class Amount { final int amount; Amount(int value) { this.amount = value; } }
