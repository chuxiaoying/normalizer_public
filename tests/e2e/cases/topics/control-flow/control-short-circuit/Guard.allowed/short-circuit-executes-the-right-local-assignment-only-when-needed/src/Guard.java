class Guard {
    static boolean allowed(boolean enabled, boolean next) {
        boolean mark = false;
        boolean unused = enabled && (mark = next);
        return mark;
    }
}
