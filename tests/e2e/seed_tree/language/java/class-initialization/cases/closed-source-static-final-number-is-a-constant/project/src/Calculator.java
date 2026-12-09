class Limits {
    static final int MINIMUM = 3;

    static {
        if (true) throw new IllegalStateException();
    }
}
class Calculator {
    static int summarize(int value) {
        return value + Limits.MINIMUM;
    }
}
