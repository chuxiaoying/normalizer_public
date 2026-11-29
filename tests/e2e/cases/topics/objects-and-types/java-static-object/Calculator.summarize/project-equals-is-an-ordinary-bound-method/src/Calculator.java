class Calculator {
    static boolean summarize(int value) {
        return new Matcher().equals(value);
    }
}

class Matcher {
    Matcher() {}

    boolean equals(int value) {
        return value > 0;
    }
}
