class Guard {
    static boolean allowed(boolean before, boolean next) {
        boolean current = before;
        return (current ^= next);
    }
}
