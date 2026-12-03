class HelloWorld {
    static int addOne(int value) {
        final int input;
        { input = value; }
        return input + 1;
    }
}
