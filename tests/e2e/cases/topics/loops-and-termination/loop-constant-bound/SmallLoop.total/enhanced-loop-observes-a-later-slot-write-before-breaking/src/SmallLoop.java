class SmallLoop {
    static int total() {
        int[] debits = new int[] {2, 4, 1, 9};
        int balance = 10;
        for (int debit : debits) {
            if (debit == 2) { debits[1] = 3; continue; }
            if (debit == 1) break;
            if (debit == 9) return debits[100];
            balance -= debit;
        }
        return balance;
    }
}
