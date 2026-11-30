import normalizer.intrinsics.N;
class BusinessAbort extends RuntimeException {}
class ReleaseFailure extends RuntimeException {}
class LocalResource implements AutoCloseable {
    final int mode;
    LocalResource(int mode) { this.mode = mode; }
    public void close() {
        if (mode == 2) throw new ReleaseFailure();
    }
}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    @N.EntryState int attempts;
    int read(boolean acquire, int mode) {
        if (!acquire) return 5;
        try (LocalResource resource = new LocalResource(mode)) {
            if (mode == 1) throw new BusinessAbort();
            return 9;
        } catch (BusinessAbort caught) {
            throw caught;
        } finally {
            attempts = attempts + 1;
        }
    }
}
