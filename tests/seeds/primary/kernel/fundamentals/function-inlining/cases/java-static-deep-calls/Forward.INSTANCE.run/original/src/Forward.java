class Forward {
    static final Forward INSTANCE = new Forward();

    static int plus(int value) {
        return value + 1;
    }

    int run(int value) {
        return this.plus(value);
    }
}
