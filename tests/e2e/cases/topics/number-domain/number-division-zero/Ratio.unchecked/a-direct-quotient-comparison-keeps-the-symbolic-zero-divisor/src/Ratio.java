class Ratio {
    static boolean unchecked(int units, int target, int divisor) {
        int bundles = units / divisor;
        return bundles - target < 0;
    }
}
