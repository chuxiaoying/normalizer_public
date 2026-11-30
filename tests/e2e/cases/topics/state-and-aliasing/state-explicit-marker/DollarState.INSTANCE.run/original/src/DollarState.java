import normalizer.intrinsics.N;

class DollarState {
    @N.EntryState
    int a$b;

    static final DollarState INSTANCE = new DollarState();

    int run(int add) {
        return a$b + add;
    }
}
