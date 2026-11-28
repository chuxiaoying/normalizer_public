import normalizer.intrinsics.N;

class FinallyService {
    @N.EntryState int attempts;

    int read(boolean fail, boolean recover) {
        try {
            if (fail) throw new IllegalArgumentException();
            return 7;
        } finally {
            attempts = 1;
            if (recover) return 9;
        }
    }
}

class Beans {
    static final FinallyService INSTANCE = new FinallyService();
}
