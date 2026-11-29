class Tariff {
    static int fee(int units) { return units + 3; }
    static int fee(long units) { return units == 4L ? 10 : 11; }
}

class Calculator {
    static int summarize(boolean useWideUnits) {
        return useWideUnits ? Tariff.fee(4L) : Tariff.fee(4);
    }
}
