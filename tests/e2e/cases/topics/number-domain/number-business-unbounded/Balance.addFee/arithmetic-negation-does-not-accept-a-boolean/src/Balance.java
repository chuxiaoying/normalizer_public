class Balance {
    static int addFee(int balance, int fee) {
        boolean waived = balance > 0;
        boolean applyFee = -waived;
        return applyFee ? balance + fee : balance;
    }
}
