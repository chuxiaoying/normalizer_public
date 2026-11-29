class Calculator {
    static long summarize() {
        return new Matcher().value(3L);
    }
}

class Matcher {
    Matcher() {}
    long value(long input) { return input + 100; }
    long value(int input) { return input + 10; }
}
