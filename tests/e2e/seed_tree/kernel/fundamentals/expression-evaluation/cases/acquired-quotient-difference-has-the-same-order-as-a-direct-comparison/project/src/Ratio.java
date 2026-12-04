class Ratio {
    static boolean unchecked(int units, int target) {
        int bundles = units / 5;
        return bundles - target < 0;
    }
}
