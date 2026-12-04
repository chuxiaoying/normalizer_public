class Recursive {
    private static int pairTariff(int units) {
        if (units <= 0) return 0;
        if (units == 1) {
            int singleTariff = units + 1;
            return singleTariff;
        }
        return pairTariff(units - 2) + 4;
    }
    static int finiteDown(boolean extraUnit) {
        return pairTariff(extraUnit ? 5 : 4);
    }
}
