class Label {
    static String make() {
        double units = 0.123456789012345678;
        return units > 0.0 ? "exact" : 1.25 + " kg";
    }
}
