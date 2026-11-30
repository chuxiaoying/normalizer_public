class Tariff {
    static int price(int units) {
        if (units == 2) return 7;
        return 2 * units + 3;
    }
}
