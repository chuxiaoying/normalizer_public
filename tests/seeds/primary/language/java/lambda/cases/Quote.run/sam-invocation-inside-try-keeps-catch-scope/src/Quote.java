interface Calculation {
    int apply(int value);
}

class Quote {
    static int run(int input) {
        Calculation calculate = value -> 10 / value;
        try {
            return calculate.apply(0);
        } catch (ArithmeticException error) {
            return input + 1;
        }
    }
}
