class Balance {
    static double addFee(double balance, double quoted, boolean preferred) {
        double fee = preferred ? quoted : 0.5;
        return fee + balance;
    }
}
