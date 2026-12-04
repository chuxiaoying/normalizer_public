class Decision {
    static int choose(boolean skip, int base) {
        int slot = base;
        if (skip) return slot;
        return ++slot;
    }
}
