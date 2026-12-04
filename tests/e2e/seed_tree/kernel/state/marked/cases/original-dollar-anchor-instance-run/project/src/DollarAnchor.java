import normalizer.intrinsics.N;

class DollarAnchor {
    @N.EntryState
    int $a;

    static final DollarAnchor INSTANCE = new DollarAnchor();

    int run(int add) {
        return $a + add;
    }
}
