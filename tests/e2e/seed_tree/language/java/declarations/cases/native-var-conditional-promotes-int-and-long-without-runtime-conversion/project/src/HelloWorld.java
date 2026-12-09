class HelloWorld {
    static long addOne(int value) {
        var chosen = value > 0 ? value : 2L;
        return finish(chosen);
    }

    static long finish(int value) { return 9; }
    static long finish(long value) { return value; }
}
