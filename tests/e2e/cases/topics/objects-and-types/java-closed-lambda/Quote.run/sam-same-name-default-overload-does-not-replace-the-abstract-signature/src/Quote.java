interface Calculation {
    int apply(int value);
    default int apply(boolean fallback) { return 90; }
}

class Quote {
    static int run(int input) {
        Calculation calculate = value -> value + 1;
        return calculate.apply(input);
    }
}
