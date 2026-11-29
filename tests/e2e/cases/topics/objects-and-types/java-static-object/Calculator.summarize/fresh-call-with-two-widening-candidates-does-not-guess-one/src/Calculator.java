class Calculator {
    static int summarize(int first, int second) {
        return new Matcher().value(first, second);
    }
}

class Matcher {
    Matcher() {}
    int value(int first, long second) { return first; }
    int value(long first, int second) { return second; }
}
