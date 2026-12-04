class Calculator {
    static int summarize(int value) {
        return new Amount(value).primary();
    }
}

record Amount(int primary) {
    Amount(int primary) {
        {
            throw new IllegalArgumentException("invalid");
        }
    }

    public int primary() {
        throw new IllegalArgumentException("accessor");
    }
}
