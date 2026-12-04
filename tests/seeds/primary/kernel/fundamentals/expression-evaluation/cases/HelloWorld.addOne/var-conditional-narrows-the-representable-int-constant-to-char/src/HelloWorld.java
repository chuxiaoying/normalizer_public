class HelloWorld {
    private static int rank(char code) {
        return code + 1;
    }

    static int addOne(boolean priority) {
        char ordinary = 'B';
        var code = priority ? 65535 : ordinary;
        return rank(code);
    }
}
