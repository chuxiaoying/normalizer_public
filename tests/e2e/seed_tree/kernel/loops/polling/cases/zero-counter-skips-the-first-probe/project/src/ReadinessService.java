import normalizer.intrinsics.N;

class ReadinessService {
    static final ReadinessService INSTANCE = new ReadinessService(new ReadinessClient());

    @N.External
    private final ReadinessClient readinessClient;

    ReadinessService(ReadinessClient readinessClient) {
        this.readinessClient = readinessClient;
    }

    int readWhenReady(int accountId) {
        int remaining = 0;
        while (remaining > 0 && !readinessClient.isReady(accountId)) {
            remaining--;
        }
        return remaining;
    }
}

class ReadinessClient {
    native boolean isReady(int accountId);
}
