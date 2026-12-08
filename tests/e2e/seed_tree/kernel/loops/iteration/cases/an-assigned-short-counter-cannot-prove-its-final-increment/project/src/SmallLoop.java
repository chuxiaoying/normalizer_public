class SmallLoop {
    static int total() {
        short i = 0;
        for (i = 32767; i <= 32767; i++) {}
        return i;
    }
}
