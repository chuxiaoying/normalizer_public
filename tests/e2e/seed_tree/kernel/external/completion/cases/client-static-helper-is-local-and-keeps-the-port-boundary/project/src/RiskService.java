import normalizer.intrinsics.N;

class RiskService {
    @N.External
    private final RiskClient riskClient;

    RiskService(RiskClient riskClient) {
        this.riskClient = riskClient;
    }

    int riskScore(int accountId) {
        try {
            return this.riskClient.fetchScore(accountId) + RiskClient.protocolVersion();
        } catch (RiskUnavailable ignored) {
            return 0;
        }
    }
}

class RiskClient {
    static int protocolVersion() { return 2; }
    native int fetchScore(int accountId) throws RiskUnavailable;
}

class RiskUnavailable extends RuntimeException {}

class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
