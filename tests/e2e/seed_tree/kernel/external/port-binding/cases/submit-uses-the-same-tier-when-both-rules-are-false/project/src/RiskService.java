import normalizer.intrinsics.N;

class RiskClient {
    native int observeScore(int accountId);
    native int submit(int tier);
}

class RiskService {
    @N.External
    private final RiskClient riskClient;

    RiskService(RiskClient riskClient) {
        this.riskClient = riskClient;
    }

    int riskScore(int accountId, boolean selected, int code) {
        int score = riskClient.observeScore(accountId);
        int whole = score / code;
        int remainder = score % code;
        boolean flag = selected ? whole > 0 : remainder > 0;
        int tier = flag ? 11 : 22;
        if (whole <= 0) {
            if (remainder <= 0) return riskClient.submit(tier);
        }
        return 0;
    }
}

class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
