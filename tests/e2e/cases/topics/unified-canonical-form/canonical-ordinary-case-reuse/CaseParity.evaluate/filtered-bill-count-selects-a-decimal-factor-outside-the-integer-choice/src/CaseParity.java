import normalizer.intrinsics.N;

class Bill {
    int id;
    @N.Nullable String memo;
}

class CaseParity {
    static double evaluate(boolean enabled, int a, int b, int shift, double adjustment, double surcharge) {
        Bill[] bills;
        /* @normalizer-ir bills = from bill as x yield { id: x.id, memo: x.memo } */
        int quantity;
        /* @normalizer-ir quantity = count from bills as b where b.memo == "go" */
        int selected = enabled ? a : b;
        double charge = quantity > 0 ? surcharge : 0.5;
        return (charge + adjustment) * ((selected + shift) * (selected - shift));
    }
}
