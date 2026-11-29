interface Calculation {
    int apply(int value);
}
class Quote {
    static int run(int input) {
        int offset = (2 + 3) * 4;
        Calculation addOffset = value -> value + offset;
        return addOffset.apply(input);
    }
}
