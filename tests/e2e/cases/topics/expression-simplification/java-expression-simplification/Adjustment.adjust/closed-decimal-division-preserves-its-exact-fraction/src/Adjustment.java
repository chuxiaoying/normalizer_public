class Adjustment {
    static double adjust(boolean correction) {
        double measuredUnits = correction ? -6.75 : 7.5;
        return measuredUnits / 2.0;
    }
}
