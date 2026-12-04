record Parcel(int units) {
    private static final class Tariff {
        static int bill(int units) {
            return units + 3;
        }
    }

    int billedUnits() {
        return Tariff.bill(units);
    }
}

class Calculator {
    static int summarize(boolean bulk) {
        return new Parcel(bulk ? 7 : 4).billedUnits();
    }
}
