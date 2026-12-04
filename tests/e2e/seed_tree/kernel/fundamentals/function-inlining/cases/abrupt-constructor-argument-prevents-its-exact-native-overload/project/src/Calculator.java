class Calculator {
    static int summarize(boolean blocked, int value, int existing) {
        try {
            if (blocked) return new Amount(reject()).read(true);
            return new Amount(existing).read(value);
        } catch (IllegalArgumentException failure) {
            return value + 1;
        }
    }

    static int reject() { throw new IllegalArgumentException(); }
}

final class Amount {
    final int amount;
    Amount(int amount) { this.amount = amount; }
    native int read(boolean urgent);
    int read(int additional) { return amount + additional; }
}
