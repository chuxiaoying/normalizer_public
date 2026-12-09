interface Calculation {
    int apply(int value);
}

class Quote {
    static int run(int input, int delta) {
        int offset = delta + 4;
        Calculation adjust = value -> value > 0 ? value + offset : -4;
        return input + adjust.apply(3) + adjust.apply(-2);
    }
}
