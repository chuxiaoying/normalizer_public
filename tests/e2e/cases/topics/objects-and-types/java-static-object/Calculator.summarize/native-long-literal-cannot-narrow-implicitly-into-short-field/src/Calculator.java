class Amount {
    short units = 1L;
}

class Calculator {
    static int summarize() {
        return new Amount().units;
    }
}
