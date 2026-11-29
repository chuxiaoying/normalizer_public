interface Rule {
    int apply(int value);
    static int shift(int value) {
        return value + 2;
    }
}

class Calculator {
    static int summarize(int value) {
        Rule rule = input -> input + 1;
        return Rule.shift(rule.apply(value));
    }
}
