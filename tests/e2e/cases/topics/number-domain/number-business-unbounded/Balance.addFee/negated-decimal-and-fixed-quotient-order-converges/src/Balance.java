class Balance {
    static double addFee(double balance, int units) {
        return -balance + (units / 5);
    }
}
