class Charge {
    final int units;

    Charge(int units) {
        this.units = units;
    }
}

class Calculator {
    private static <String> String keep(String charge) {
        return charge;
    }

    static int summarize(boolean expedited) {
        Charge original = new Charge(expedited ? 12 : 5);
        Charge selected = keep(original);
        return selected == original ? selected.units : -1;
    }
}
