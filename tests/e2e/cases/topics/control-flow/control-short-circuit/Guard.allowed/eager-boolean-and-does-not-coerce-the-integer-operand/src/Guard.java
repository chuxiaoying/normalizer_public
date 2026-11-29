class Guard {
    static boolean allowed(boolean approved, int units) {
        return approved & units;
    }
}
