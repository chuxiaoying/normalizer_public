interface Calculation {
    int apply(int value);
    private int helper(int value) { return 1 / value; }
}
class Calculator {
    static int summarize(int value) {
        Calculation c = input -> input + 3;
        return c.apply(value);
    }
}
