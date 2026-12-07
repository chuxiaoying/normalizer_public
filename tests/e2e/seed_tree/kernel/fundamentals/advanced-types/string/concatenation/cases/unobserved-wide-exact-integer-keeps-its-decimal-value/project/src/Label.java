class Label {
    static String make() {
        double units = 1e27;
        return units > 0.0 ? "exact" : 1.25 + " kg";
    }
}
