class HelloWorld {
    static int addOne(int value) {
        final var local = value;
        local = 3;
        return local;
    }
}
