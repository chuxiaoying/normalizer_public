import normalizer.intrinsics.N;

class RiskService {
    @N.External private final RiskClient riskClient;
    RiskService(RiskClient riskClient) { this.riskClient = riskClient; }
    int riskScore(int id) { return riskClient.fetchScore(id); }
}
class RiskClient {
    native int fetchScore(@N.Nullable int id);
}
class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
