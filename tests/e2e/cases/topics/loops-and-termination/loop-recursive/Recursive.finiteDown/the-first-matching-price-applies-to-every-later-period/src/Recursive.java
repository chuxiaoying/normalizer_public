class Recursive {
    private static int price(int units) {
        if (units <= 3) return 2;
        if (units == 4) return 7;
        if (units == 4) return 99;
        return price(units - 2) + 3;
    }

    static int finiteDown(boolean extraUnit) {
        return price(extraUnit ? 8 : 7);
    }
}
