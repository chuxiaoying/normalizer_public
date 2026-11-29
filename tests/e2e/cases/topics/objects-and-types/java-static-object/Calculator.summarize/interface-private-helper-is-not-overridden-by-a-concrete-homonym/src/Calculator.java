interface Rule {
    int base(int value);
    default int compute(int value) { return this.shift(value); }
    private int shift(int value) { return base(value) + 2; }
}
class Concrete implements Rule {
    public int base(int value) { return value + 1; }
    public int shift(int value) { return value + 100; }
}
class Calculator {
    static int summarize(int value) {
        Rule rule = new Concrete();
        return rule.compute(value);
    }
}
