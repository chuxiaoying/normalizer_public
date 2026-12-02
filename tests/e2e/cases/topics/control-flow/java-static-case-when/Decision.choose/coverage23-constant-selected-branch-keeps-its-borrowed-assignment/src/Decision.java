class Decision {
    static int choose(int fallback, int actual) {
        boolean selected = 15 > 11;
        int value = fallback;
        if (selected) value = actual;
        return value;
    }
}
