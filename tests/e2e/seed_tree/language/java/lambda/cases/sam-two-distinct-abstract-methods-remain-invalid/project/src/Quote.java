interface Calculation {
    int apply(int value);
    int different(int value);
}

class Quote {
    static int run(int input) {
        Calculation calculate = value -> value + 1;
        return calculate.apply(input);
    }
}
