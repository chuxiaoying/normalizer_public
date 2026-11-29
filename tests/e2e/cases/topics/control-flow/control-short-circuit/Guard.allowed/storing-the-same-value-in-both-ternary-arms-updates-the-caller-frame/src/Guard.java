class Guard {
    static int allowed(boolean path, int before, int after) {
        int current = before;
        int unused = path ? (current = after) + 1 : 2 + (current = after);
        return current;
    }
}
