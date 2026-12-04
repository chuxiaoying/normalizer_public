class Rate {
    final double surcharge;
    Rate(int surcharge) { this.surcharge = surcharge; }
    double quote() { return surcharge * 0.5; }
}
class Calculator {
    static double summarize(boolean priority) {
        return priority ? new Rate(7).quote() : new Rate(3).quote();
    }
}
