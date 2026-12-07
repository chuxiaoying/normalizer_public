class System {
    static boolean consistent(int allocated, int requested, boolean authorized) {
        boolean fixedGap = 2 * allocated - 2 * requested == 4;
        return (fixedGap & authorized) | ((allocated != requested + 2) & authorized);
    }
}
