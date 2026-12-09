import normalizer.intrinsics.N;

class RemoteError extends RuntimeException {}

class LocalResource {
    public void close() throws RemoteError { throw new RemoteError(); }
}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService(new ScoreClient());

    @N.External
    private final ScoreClient client;
    @N.EntryState
    int attempts;

    FinallyService(ScoreClient client) { this.client = client; }

    int read(int accountId) {
        try {
            LocalResource resource = new LocalResource();
            boolean failed = false;
            try {
                return client.fetch(accountId);
            } catch (RemoteError primary) {
                failed = true;
                throw primary;
            } finally {
                if (failed) {
                    try {
                        resource.close();
                    } catch (RemoteError secondary) {
                        // The enclosing handler does not inspect suppressed failures.
                    }
                } else {
                    resource.close();
                }
            }
        } catch (RemoteError ignored) {
            return 0;
        } finally {
            attempts = attempts + 1;
        }
    }
}

class ScoreClient {
    native int fetch(int accountId) throws RemoteError;
}
