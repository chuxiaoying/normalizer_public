import normalizer.intrinsics.N;
class Error extends RuntimeException {}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    @N.EntryState int attempts;
    int read(boolean fail) {
        if (fail) {
            attempts = attempts + 1;
            throw new Error();
        }
        return attempts;
    }
}
