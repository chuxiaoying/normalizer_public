class Guard {
    static int allowed(boolean flag, int start) {
        int value = start;
        try { boolean used = pass(flag) && (value++ > 0);
        return value; }
        catch (IllegalArgumentException ignored) { return value; }
    }
    static boolean pass(boolean flag) { if (flag) throw new IllegalArgumentException("left"); return true; }
}
