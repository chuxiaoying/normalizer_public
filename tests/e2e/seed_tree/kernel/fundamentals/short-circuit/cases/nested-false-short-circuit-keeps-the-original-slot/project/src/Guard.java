class Guard {
    static int allowed(int start) {
        int value = start;
        boolean used = false && (value++ > 0);
        return value;
    }
}
