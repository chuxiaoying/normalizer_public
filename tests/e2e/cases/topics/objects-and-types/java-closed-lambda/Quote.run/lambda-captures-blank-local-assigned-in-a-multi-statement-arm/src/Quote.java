interface Calculation { int apply(int value); }
class Quote {
    static int run(boolean priority, int input) {
        int offset;
        if (priority) {
            int base = 2;
            offset = base + 1;
        } else {
            offset = 8;
        }
        Calculation calc = value -> value + offset;
        return calc.apply(input);
    }
}
