class Calculator {
    static int amount(int units) { return 999; }
    static int amount(short units) {
        return units + 2;
    }

    static int summarize(boolean compact) {
        byte compactUnits = -10;
        short fullUnits = 300;
        var units = compact ? compactUnits : fullUnits;
        return amount(units);
    }
}
