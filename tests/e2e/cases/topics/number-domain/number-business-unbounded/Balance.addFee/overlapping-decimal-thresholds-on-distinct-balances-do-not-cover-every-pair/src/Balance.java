class Balance {
    static boolean addFee(double debit, double credit) {
        return (debit < 0.75) | (credit > 0.25);
    }
}
