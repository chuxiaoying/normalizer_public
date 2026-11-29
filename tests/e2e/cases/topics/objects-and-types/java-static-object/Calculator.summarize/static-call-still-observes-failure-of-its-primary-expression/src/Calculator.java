class Tariff {
    Tariff(boolean invalid) {
        if (invalid) throw new IllegalArgumentException("invalid tariff");
    }
    static int quote(int units) { return units * 2; }
}
class Calculator {
    static int summarize(boolean invalid) {
        try {
            return new Tariff(invalid).quote(4);
        } catch (IllegalArgumentException failure) {
            return 3;
        }
    }
}
