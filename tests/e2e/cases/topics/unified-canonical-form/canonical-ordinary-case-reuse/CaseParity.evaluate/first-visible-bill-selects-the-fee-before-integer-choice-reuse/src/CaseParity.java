import normalizer.intrinsics.N;

class Bill {
    int id;
    @N.Nullable String memo;
}

class CaseParity {
    static double evaluate(boolean enabled, int a, int b, int shift, double adjustment, double surcharge) {
        Bill[] bills;
        /* @normalizer-ir bills = from bill as x yield { id: x.id, memo: x.memo } */
        boolean chosen;
        /* @normalizer-ir chosen = first from bills as b where b.memo != "hidden" order by b.id yield b.memo == "go" else false */
        int selected = enabled ? a : b;
        double charge = chosen ? surcharge : 0.5;
        return (charge + adjustment) * ((selected + shift) * (selected - shift));
    }
}
