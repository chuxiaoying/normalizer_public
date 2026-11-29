class Ratio {
    static boolean unchecked(int units, int ceiling) {
        int bundles = units / 5;
        return ceiling - bundles < 0;
    }
}
