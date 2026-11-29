class Calculator {
    static boolean summarize(boolean enabled) {
        return new Matcher().equals(enabled);
    }
}

class Matcher {
    Matcher() {}
    boolean equals(boolean value) { return !value; }
    boolean equals(int value) { return value > 0; }
}
