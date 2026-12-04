class HelloWorld {
    static int addOne(boolean enabled, int value) {
        int input;
        try {
            if (enabled) input = value;
            else return 7;
            return input;
        } catch (NullPointerException ignored) {
            return 11;
        }
    }
}
