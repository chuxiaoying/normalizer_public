class Balance {
    static double addFee(double balance, double fee, double credit) {
        double net = balance - fee;
        return (net + credit) + net;
    }
}
