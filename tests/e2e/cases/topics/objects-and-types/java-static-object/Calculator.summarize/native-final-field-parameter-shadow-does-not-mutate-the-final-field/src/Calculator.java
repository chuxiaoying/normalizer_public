class Calculator {
    static int summarize(int value) {
        Amount holder = new Amount(); return holder.read(value);
    }
}
class Amount { final int amount = 7; Amount() {} int read(int amount) { amount = amount + 1; return this.amount + amount; } }
