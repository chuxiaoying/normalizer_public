class Calculator {
    static int summarize(int value) {
        return value + 10 * new Amount(-7).primary() + new Amount(1).primary();
    }
}
record Amount(int primary) {
    Amount {
        if (primary < 0) {
            primary = 0;
        } else {
            primary += 2;
        }
    }
}
