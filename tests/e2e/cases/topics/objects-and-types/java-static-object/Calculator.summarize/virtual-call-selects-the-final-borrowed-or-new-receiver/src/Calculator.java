interface Pricing {
    int price();
}

final class Retail implements Pricing {
    final int units;

    Retail(int units) {
        this.units = units;
    }

    public int price() {
        return units;
    }
}

final class Bulk implements Pricing {
    public int price() {
        return 22;
    }
}

class Calculator {
    static int summarize(Retail supplied, boolean bulk) {
        Pricing selected = bulk ? new Bulk() : supplied;
        return selected.price();
    }
}
