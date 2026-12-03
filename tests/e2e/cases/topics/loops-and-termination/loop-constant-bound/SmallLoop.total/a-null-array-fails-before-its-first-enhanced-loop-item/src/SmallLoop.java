import normalizer.intrinsics.N;
class SmallLoop {
    static int total(@N.Nullable int[] debits) {
        int stock = 7;
        if (debits == null) {
            for (int debit : debits) stock -= debit;
        }
        return stock;
    }
}
