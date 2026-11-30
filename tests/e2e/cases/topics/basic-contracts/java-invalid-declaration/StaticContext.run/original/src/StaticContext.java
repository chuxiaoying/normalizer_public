class StaticContext {
    int plus(int value) {
        return value + 1;
    }

    static int run(int value) {
        return StaticContext.plus(value);
    }
}
