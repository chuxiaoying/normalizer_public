import normalizer.intrinsics.N;

class RiskService {
    @N.External private final RiskClient riskClient;
    RiskService(RiskClient riskClient) { this.riskClient = riskClient; }
    int riskScore(String id) { return riskClient.fetchScore(id); }
}
class RiskClient {
    native int fetchScore(@N.Nullable(reason = "memo") String id);
}
class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
