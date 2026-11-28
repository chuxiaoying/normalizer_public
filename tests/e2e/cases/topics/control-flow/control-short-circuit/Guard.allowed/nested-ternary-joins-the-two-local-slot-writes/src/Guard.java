class Guard {
    static int allowed(boolean flag, int start) {
        int value = start;
        int used = flag ? ++value : value--;
        return value;
    }
}
