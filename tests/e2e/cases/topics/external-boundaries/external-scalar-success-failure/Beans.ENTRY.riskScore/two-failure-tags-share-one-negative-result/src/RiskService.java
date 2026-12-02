import normalizer.intrinsics.N;

class RiskService {
    @N.External
    private final RiskClient riskClient;

    RiskService(RiskClient riskClient) {
        this.riskClient = riskClient;
    }

    int riskScore(int accountId) {
        try {
            return riskClient.fetchScore(accountId);
        } catch (Unavailable | Timeout ignored) {
            return -6;
        }
    }
}

class RiskClient {
    native int fetchScore(int accountId) throws Unavailable, Timeout;
}

class Unavailable extends RuntimeException {}

class Timeout extends RuntimeException {}

class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
