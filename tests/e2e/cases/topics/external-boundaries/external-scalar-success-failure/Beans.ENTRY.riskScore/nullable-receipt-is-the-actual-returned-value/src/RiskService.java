import normalizer.intrinsics.N;

class RiskService {
    @N.External
    private final RiskClient riskClient;

    RiskService(RiskClient riskClient) { this.riskClient = riskClient; }

    @N.Nullable
    String riskScore(int accountId) { return riskClient.fetchScore(accountId); }
}
class RiskClient {
    @N.Nullable
    native String fetchScore(int accountId);
}
class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
