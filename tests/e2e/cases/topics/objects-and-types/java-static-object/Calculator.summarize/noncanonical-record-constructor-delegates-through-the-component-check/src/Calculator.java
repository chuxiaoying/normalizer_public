record Parcel(int units) {
    Parcel {
        units *= 2;
    }

    Parcel(boolean fragile) {
        this(fragile ? 7 : 3);
    }
}

class Calculator {
    static int summarize(boolean fragile) {
        return new Parcel(fragile).units();
    }
}
