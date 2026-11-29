class Guard {
    static boolean allowed(boolean next) {
        boolean mark = !next;
        boolean current = true;
        boolean unused = (current |= (mark = next));
        return mark;
    }
}
