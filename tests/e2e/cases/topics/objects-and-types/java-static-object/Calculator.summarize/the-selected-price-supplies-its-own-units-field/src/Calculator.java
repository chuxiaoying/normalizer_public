class Price {
    final int units;

    Price(int units) {
        this.units = units;
    }
}

class Calculator {
    static int summarize(boolean retail) {
        Price shelf = new Price(11);
        Price wholesale = new Price(7);
        return (retail ? shelf : wholesale).units;
    }
}
