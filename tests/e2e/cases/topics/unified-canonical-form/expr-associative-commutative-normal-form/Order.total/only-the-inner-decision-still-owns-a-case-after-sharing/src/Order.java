class Order {
    static int total(boolean enabled, int approved, int fallback, int offset, int factor, int charge) {
        int selected = enabled ? approved : fallback;
        int net = (selected + offset) * factor - charge;
        return (net + approved) * (fallback - net) - selected;
    }
}
