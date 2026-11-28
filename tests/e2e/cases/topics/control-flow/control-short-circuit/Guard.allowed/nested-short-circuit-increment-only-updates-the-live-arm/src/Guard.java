class Guard {
    static int allowed(boolean flag, int start) {
        int value = start;
        boolean used = flag && (value++ > 0);
        return value;
    }
}
