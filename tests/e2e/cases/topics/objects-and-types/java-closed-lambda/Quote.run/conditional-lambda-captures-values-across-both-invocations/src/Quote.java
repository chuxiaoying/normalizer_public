interface Calculation {
    int apply(int value);
}

class Quote {
    static int run(int input, int delta) {
        int offset = 4;
        Calculation adjust = value -> value > 0 ? value + offset : -offset;
        return input + adjust.apply(3) + adjust.apply(-2);
    }
}
