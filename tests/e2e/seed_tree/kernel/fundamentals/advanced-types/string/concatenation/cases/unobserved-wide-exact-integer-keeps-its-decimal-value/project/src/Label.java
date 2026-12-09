class Label {
    static String make() {
        double units = 1e27;
        return units > 999999999999999999999999999.0 ? "exact" : 1.25 + " kg";
    }
}
