class Guard {
    static boolean allowed(double x, double y, double z) {
        return x + y + z == 0 ? x + y - z == 1 : false;
    }
}
