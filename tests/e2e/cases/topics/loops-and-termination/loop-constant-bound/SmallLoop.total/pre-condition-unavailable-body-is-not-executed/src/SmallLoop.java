class SmallLoop {
    static native int unavailable();
    static int total(int value) {
        int left = 0;
        while (left > 0) { value = unavailable(); }
        return value;
    }
}
