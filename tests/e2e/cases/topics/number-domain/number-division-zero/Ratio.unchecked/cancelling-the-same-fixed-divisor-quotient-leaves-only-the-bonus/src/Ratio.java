class Ratio {
    static int unchecked(int units) {
        int bundles = units / 5;
        int promotionalTotal = bundles + 7;
        return promotionalTotal - bundles;
    }
}
