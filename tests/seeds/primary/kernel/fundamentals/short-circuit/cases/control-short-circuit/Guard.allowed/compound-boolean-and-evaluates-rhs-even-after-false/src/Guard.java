class Guard {
    static boolean allowed(boolean next) {
        boolean mark = !next;
        boolean current = false;
        boolean unused = (current &= (mark = next));
        return mark;
    }
}
