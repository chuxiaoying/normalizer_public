class Guard {
    static int allowed(int start) {
        int value = start;
        try { boolean used = (value++ > 0) ^ hit();
        return value; }
        catch (IllegalArgumentException ignored) { return value; }
    }
    static boolean hit() { throw new IllegalArgumentException("right"); }
}
