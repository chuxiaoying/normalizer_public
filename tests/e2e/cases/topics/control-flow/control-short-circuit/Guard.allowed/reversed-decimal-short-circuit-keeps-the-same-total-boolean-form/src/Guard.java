class Guard {
    static boolean allowed(double x, double y, double z) {
        return x + y - z == 1 && x + y + z == 0;
    }
}
