import normalizer.intrinsics.N;

class LocalResource {
    private final FinallyService owner;

    LocalResource(FinallyService owner) { this.owner = owner; }

    public void close() { owner.attempts = owner.attempts + 10; }
}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    @N.EntryState
    int attempts;

    int read(int accountId) {
        try {
            LocalResource resource = new LocalResource(this);
            try {
                attempts = attempts + accountId;
            } finally {
                resource.close();
            }
        } finally {
            attempts = attempts + 1;
        }
        return attempts;
    }
}
