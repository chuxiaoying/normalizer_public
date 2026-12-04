class HelloWorld {
    static int addOne(boolean first, boolean ready, int value) {
        int input;
        try {
            if (first) {
                if (ready) input = value;
                else return 7;
            } else {
                if (ready) input = 7;
                else return 7;
            }
            return input;
        } catch (NullPointerException ignored) {
            return 11;
        }
    }
}
