import normalizer.intrinsics.N;

class UnderscoreState {
    @N.EntryState
    int _x;

    static final UnderscoreState INSTANCE = new UnderscoreState();

    int run(int add) {
        return _x + add;
    }
}
