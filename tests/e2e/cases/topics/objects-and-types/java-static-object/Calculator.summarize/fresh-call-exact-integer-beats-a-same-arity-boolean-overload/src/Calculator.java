class Calculator {
    static boolean summarize(int number) {
        return new Matcher().equals(number);
    }
}

class Matcher {
    Matcher() {}
    boolean equals(boolean value) { return !value; }
    boolean equals(int value) { return value > 0; }
}
