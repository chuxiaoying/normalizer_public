interface Rule {
    int base(int value);
    default int compute(int value) {
        return Rule.shift(base(value));
    }
    static int shift(int value) {
        return value + 2;
    }
}

class Concrete implements Rule {
    public int base(int value) {
        return value + 1;
    }
}

class Calculator {
    static int summarize(int value) {
        Rule rule = new Concrete();
        return rule.compute(value);
    }
}
