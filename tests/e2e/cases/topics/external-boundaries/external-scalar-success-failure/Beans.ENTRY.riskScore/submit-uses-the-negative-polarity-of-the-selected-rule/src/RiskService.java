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

    int riskScore(int accountId, boolean selected, int code, @N.Nullable String note) {
        int score = riskClient.observeScore(accountId);
        int whole = score / code;
        boolean flag = selected ? whole > 0 : note != null;
        int tier = flag ? 11 : 22;
        if (whole <= 0) {
            if (note != null) return riskClient.submit(tier);
        }
        return 0;
    }
}

class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
