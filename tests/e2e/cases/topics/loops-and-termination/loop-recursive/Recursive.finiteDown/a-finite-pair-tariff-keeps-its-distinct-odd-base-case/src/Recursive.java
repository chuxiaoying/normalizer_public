class Recursive {
    private static int pairPrice(int units) {
        if (units <= 0) return 0;
        if (units == 1) return 1;
        return pairPrice(units - 2) + 3;
    }

    static int finiteDown(boolean extraUnit) {
        return pairPrice(extraUnit ? 5 : 4);
    }
}
