class Guard {
    static boolean allowed(boolean initial, boolean next) {
        boolean local = initial;
        local &= next;
        return local;
    }
}
