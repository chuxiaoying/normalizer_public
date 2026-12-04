interface Calculation {
    int apply(int value);
    default int helper(int value) { return -value; }
    default int unused(int value) { return 1 / value; }
}

class Quote {
    static int run(int input) {
        Calculation calculate = value -> value + 1;
        return calculate.apply(input);
    }
}
