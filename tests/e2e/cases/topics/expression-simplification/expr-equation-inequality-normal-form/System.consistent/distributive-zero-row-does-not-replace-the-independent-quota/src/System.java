class System {
    static boolean consistent(int allocated, int requested, int units) {
        boolean sameTotals = 2 * (allocated + requested) == 2 * allocated + 2 * requested;
        boolean quota = units == 4;
        return (sameTotals & quota) | quota;
    }
}
