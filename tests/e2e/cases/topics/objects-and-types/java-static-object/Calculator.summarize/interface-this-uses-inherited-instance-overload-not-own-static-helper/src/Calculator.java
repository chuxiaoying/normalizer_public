interface ParentRule {
    int shift(boolean preferred);
}

interface Rule extends ParentRule {
    static int shift(int value) { return value + 100; }
    default int compute(int value) { return value + this.shift(true); }
}

class Concrete implements Rule {
    public int shift(boolean preferred) { return preferred ? 3 : 9; }
}

class Calculator {
    static int summarize(int value) {
        Rule rule = new Concrete();
        return rule.compute(value);
    }
}
