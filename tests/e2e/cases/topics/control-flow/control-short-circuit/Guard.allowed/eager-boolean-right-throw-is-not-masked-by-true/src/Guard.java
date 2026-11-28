class Guard {
    static boolean allowed() {
        return true | fail();
    }

    static boolean fail() { throw new IllegalArgumentException("right"); }
}
