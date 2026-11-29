class System {
    static boolean consistent(int x, int y, int z, int limit) {
        return (x + y + z == 4) & (limit == 7) & (2 * x + 2 * y + 2 * z == 8);
    }
}
