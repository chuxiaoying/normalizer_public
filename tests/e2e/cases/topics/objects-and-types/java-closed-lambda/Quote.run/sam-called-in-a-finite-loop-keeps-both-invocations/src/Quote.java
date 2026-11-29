interface Calculation {
    int apply(int value);
}

class Quote {
    static int run(int input) {
        Calculation calculate = value -> value + 1;
        int total = input;
        for (int i = 0; i < 2; i++) {
            total += calculate.apply(i);
        }
        return total;
    }
}
