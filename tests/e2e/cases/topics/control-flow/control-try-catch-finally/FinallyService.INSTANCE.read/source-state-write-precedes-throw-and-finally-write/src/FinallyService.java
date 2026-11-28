import normalizer.intrinsics.N;

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    @N.EntryState int attempts;

    int read(boolean fail) {
        try {
            this.attempts = 2;
            if (fail) throw new IllegalArgumentException("original");
            return 7;
        } finally {
            this.attempts = 9;
        }
    }
}
