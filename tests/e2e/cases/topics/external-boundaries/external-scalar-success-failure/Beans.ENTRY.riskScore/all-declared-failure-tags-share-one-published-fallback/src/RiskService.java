import normalizer.intrinsics.N;

class RiskService {
    @N.External
    private final RiskClient riskClient;

    RiskService(RiskClient riskClient) {
        this.riskClient = riskClient;
    }

    int riskScore(int accountId) {
        int score = 0;
        try {
            score = riskClient.fetchScore(accountId);
        } catch (Timeout | Unavailable ignored) {
            score = -1;
        }
        return riskClient.publish(score);
    }
}

class RiskClient {
    native int fetchScore(int accountId) throws Timeout, Unavailable;
    native int publish(int score);
}

class Timeout extends RuntimeException {}
class Unavailable extends RuntimeException {}

class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
