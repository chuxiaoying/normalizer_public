class SmallLoop {
    static int total(boolean consolidated) {
        int[] debits = consolidated ? new int[] {2, 4, 1} : new int[] {3, 2};
        int remaining = 20;
        for (int debit : debits) remaining -= debit;
        return remaining;
    }
}
