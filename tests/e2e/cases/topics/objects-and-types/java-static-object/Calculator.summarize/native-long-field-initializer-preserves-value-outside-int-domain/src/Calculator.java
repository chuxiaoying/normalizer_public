class Amount {
    long offset = 4_000_000_000L;
}

class Calculator {
    static long summarize(long value) {
        return value + new Amount().offset;
    }
}
