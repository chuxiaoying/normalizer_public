class Adjustment {
    static long adjust(boolean correction) {
        double units = correction ? -2.75 : 3.75;
        return (long) units;
    }
}
