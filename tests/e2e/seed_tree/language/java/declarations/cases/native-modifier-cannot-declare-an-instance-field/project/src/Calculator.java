class Calculator {
    private final native int standard = 12;

    static int summarize(boolean expedited) {
        return new Calculator().limit(expedited);
    }

    int limit(boolean expedited) {
        return expedited ? standard + 7 : standard;
    }
}
