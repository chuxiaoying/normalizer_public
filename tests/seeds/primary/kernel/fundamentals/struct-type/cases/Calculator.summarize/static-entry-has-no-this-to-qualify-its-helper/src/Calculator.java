class Calculator {
    static int summarize(boolean expedited) {
        return this.limit(expedited);
    }

    static int limit(boolean expedited) {
        return expedited ? 19 : 12;
    }
}
