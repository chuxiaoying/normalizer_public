class Calculator {
    static int summarize(int value) {
        return Amount.adjusted(value);
    }
}
record Amount(int primary) {
    Amount {
        {
            int adjustment = 4;
            primary += adjustment;
        }
    }

    static int adjusted(int value) {
        return new Amount(value + 3).primary();
    }
}
