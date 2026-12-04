record Amount(int units) {
    Amount(int units) {
        if (belowMinimum(units)) {
            this.units = 0;
        } else {
            this.units = units;
        }
    }
    private static boolean belowMinimum(int units) {
        return units < 0;
    }
}
class Calculator {
    static int summarize(int units) {
        return new Amount(units).units();
    }
}
