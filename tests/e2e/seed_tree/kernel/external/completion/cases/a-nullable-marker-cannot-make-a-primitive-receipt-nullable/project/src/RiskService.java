import normalizer.intrinsics.N;

class RiskService {
    @N.External private final RiskClient riskClient;
    RiskService(RiskClient riskClient) { this.riskClient = riskClient; }
    int riskScore(int id) { return riskClient.fetchScore(id); }
}
class RiskClient {
    @N.Nullable native int fetchScore(int id);
}
class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
