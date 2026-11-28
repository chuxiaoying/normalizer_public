import normalizer.intrinsics.N;

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    @N.EntryState int attempts;

    int read(boolean fail) {
        try {
            try {
                if (fail) throw new IllegalArgumentException("original");
                return 7;
            } catch (RuntimeException seen) {
                throw seen;
            }
        } catch (IllegalArgumentException caught) {
            return 3;
        } finally {
            attempts = 9;
        }
    }
}
