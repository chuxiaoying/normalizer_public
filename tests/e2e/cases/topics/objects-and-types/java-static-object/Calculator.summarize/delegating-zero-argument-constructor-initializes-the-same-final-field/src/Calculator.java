class Fee {
    final int units;

    Fee() {
        this(4);
    }

    Fee(int units) {
        this.units = units;
    }
}

class Calculator {
    static int summarize(boolean bulk) {
        Fee fee = bulk ? new Fee(11) : new Fee();
        return fee.units;
    }
}
