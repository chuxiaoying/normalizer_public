record Parcel(int units) {
    private static final int PACKAGING_UNITS = 3;

    int billedUnits() {
        return units + PACKAGING_UNITS;
    }
}

class Calculator {
    static int summarize(boolean bulk) {
        Parcel parcel = new Parcel(bulk ? 7 : 4);
        return parcel.billedUnits();
    }
}
