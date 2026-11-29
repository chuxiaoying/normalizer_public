import normalizer.intrinsics.N;

class LocalResource implements AutoCloseable {
    private final FinallyService owner;

    LocalResource(FinallyService owner, int initial) {
        this.owner = owner;
    }

    public void close() {
        owner.attempts += 10;
    }
}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    @N.EntryState int attempts;

    int read() {
        try (LocalResource resource = new LocalResource(this, (new int[]{})[0])) {
            attempts += 1;
            return 7;
        } catch (ArrayIndexOutOfBoundsException empty) {
            return 0;
        } finally {
            attempts += 100;
        }
    }
}
