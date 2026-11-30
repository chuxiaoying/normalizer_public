import normalizer.intrinsics.N;

class RiskClient {
    native int fetchScore(int tier);
}

class RiskService {
    @N.External
    private final RiskClient client;

    RiskService(RiskClient client) {
        this.client = client;
    }

    int riskScore(boolean publish, int unit0, int unit1, int unit2, int unit3, int unit4,
                  int unit5, int unit6, int unit7, int unit8) {
        boolean highTier = unit0 > 1 || unit1 > 2;
        highTier = highTier && unit2 > 3;
        highTier = highTier || unit3 < 4;
        highTier = highTier && unit4 > 5;
        highTier = highTier || unit5 > 6;
        highTier = highTier && unit6 < 7;
        highTier = highTier || unit7 > 8;
        highTier = highTier && unit8 > 9;
        int tier = highTier ? 3 : 7;
        if (publish) return client.fetchScore(tier);
        return 0;
    }
}

class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
