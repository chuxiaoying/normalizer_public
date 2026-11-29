interface Calculation {
    int apply(int value) throws IllegalArgumentException;
}
class Quote {
    static int run(int input) {
        Calculation add = value -> value + 2;
        return add.apply(input);
    }
}
