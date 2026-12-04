class Calculator {
    static int summarize(boolean available) {
        return new Amount(available, 9).primary();
    }
}

record Amount(boolean available, int primary) {
    Amount(boolean available, int primary) {
        if (available) {
            throw new IllegalArgumentException("reserved");
        } else {
            throw new IllegalArgumentException("missing");
        }
    }

    public int primary() {
        throw new IllegalArgumentException("accessor");
    }
}
