interface Rule {
    private static int privateShift(int value) { return value + 2; }
}
class Calculator {
    static int summarize(int value) { return Rule.privateShift(value); }
}
