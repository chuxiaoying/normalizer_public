class Guard {
    static boolean allowed(boolean active, int value) {
        return !active || 10 / value <= 0 || active;
    }
}
