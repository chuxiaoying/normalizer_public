class Calculator {
    static int summarize(int value) {
        return new Amount(value).primary();
    }
}
record Amount(int primary) {
    Amount {
        {
            if (primary < 0) {
                throw new IllegalArgumentException("invalid");
            } else {
                int step = 3;
                primary += step;
            }
        }
    }
}
