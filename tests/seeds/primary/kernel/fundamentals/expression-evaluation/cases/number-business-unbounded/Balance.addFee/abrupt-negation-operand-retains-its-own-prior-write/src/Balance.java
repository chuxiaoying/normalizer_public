import normalizer.intrinsics.N;

class Balance {
    static final Balance INSTANCE = new Balance();
    @N.EntryState int stage;

    int addFee() {
        return -stageAndReject();
    }

    private int stageAndReject() {
        stage = 3;
        throw new IllegalArgumentException("fee unavailable");
    }
}
