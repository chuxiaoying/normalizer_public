import normalizer.intrinsics.N;

class ReadinessService {
    static final ReadinessService INSTANCE = new ReadinessService(new ReadinessClient());

    @N.External
    private final ReadinessClient readinessClient;

    ReadinessService(ReadinessClient readinessClient) {
        this.readinessClient = readinessClient;
    }

    int readWhenReady(int accountId) {
        int remaining = 1;
        while (!readinessClient.isReady(accountId)
                && remaining > 0) {
            remaining--;
        }
        return remaining;
    }
}

class ReadinessClient {
    native boolean isReady(int accountId) throws Offline;
}

class Offline extends RuntimeException {}
