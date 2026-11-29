interface Rule {
    static int compute(int value) { return privateShift(value); }
    private static int privateShift(int value) { return value + 2; }
}
class Calculator {
    static int summarize(int value) { return Rule.compute(value); }
}
