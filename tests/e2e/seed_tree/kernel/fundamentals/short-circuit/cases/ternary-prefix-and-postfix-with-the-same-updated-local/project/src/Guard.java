class Guard {
    static int allowed(int next, boolean choose) {
        int current = next;
        int ignored = choose ? (++current) + 1 : 2 + (current++);
        return current;
    }
}
