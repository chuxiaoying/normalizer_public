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
        } catch (java.lang.IllegalArgumentException ignored) {
            return -7;
        }
    }
}

class RiskClient {
    native int fetchScore(int accountId) throws java.lang.IllegalArgumentException;
}


class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
