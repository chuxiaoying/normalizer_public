class Calculator {
    static boolean summarize(boolean enabled) {
        return new Matcher().equals('A');
    }
}

class Matcher {
    Matcher() {}
    boolean equals(int value) { return false; }
    boolean equals(char value) { return true; }
}
