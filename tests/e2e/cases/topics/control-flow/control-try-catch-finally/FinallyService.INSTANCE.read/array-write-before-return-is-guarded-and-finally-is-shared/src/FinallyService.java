import normalizer.intrinsics.N;

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    @N.EntryState int attempts;

    int read(int[] values, int next) {
        try {
            values[0] = next;
            return 7;
        } catch (ArrayIndexOutOfBoundsException caught) {
            return 9;
        } finally {
            this.attempts = 10;
        }
    }
}
