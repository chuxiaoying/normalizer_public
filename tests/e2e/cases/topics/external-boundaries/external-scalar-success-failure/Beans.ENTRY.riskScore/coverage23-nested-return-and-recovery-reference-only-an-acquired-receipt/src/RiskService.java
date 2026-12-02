import normalizer.intrinsics.N;

class RiskService {
    @N.External
    private final RiskClient riskClient;

    RiskService(RiskClient riskClient) {
        this.riskClient = riskClient;
    }

    int riskScore(int accountId, boolean enabled, boolean bonus) {
        int score = 0;
        if (enabled) {
            try {
                int observed = riskClient.fetchScore(accountId);
                score = bonus ? 18 + observed : observed;
            } catch (Timeout ignored) {
                score = -1;
            }
        }
        return riskClient.publish(score);
    }
}

class RiskClient {
    native int fetchScore(int accountId) throws Timeout;
    native int publish(int score);
}

class Timeout extends RuntimeException {}

class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
