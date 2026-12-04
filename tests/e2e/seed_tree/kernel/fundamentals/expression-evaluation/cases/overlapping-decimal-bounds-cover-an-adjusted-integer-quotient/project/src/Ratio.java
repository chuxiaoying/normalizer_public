class Ratio {
    static boolean unchecked(int units) {
        int packages = units / 5;
        double adjusted = packages + 0.5;
        return adjusted < 0.5 || adjusted > 0.25;
    }
}
