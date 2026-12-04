class SmallLoop {
    static int total() {
        int balance = 11;
        try {
            for (int debit : new int[-1]) balance -= debit;
        } catch (NegativeArraySizeException failed) {
            return balance;
        }
        return 0;
    }
}
