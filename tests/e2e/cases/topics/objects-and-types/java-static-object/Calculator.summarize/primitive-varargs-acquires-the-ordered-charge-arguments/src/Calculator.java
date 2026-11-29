class Calculator {
    static int amount(int... charges) {
        return charges[0] + charges[1];
    }

    static int summarize(boolean expedited) {
        return amount(4, expedited ? 7 : 2);
    }
}
