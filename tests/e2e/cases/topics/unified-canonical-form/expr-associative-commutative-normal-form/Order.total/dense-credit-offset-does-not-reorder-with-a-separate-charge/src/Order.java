class Order {
    static double total(double credit, double charge) {
        double adjusted = credit + 2;
        return adjusted - charge;
    }
}
