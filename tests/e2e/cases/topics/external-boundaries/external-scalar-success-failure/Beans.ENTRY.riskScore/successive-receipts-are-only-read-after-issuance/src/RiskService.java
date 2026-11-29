import normalizer.intrinsics.N;
class Timeout extends RuntimeException {}
class RiskClient {
    native int quote() throws Timeout;
    native int reserve() throws Timeout;
}
class RiskService {
    @N.External private final RiskClient riskClient;
    RiskService(RiskClient riskClient) { this.riskClient = riskClient; }
    int riskScore(boolean enabled) {
        if (!enabled) return 0;
        try {
            int quote = riskClient.quote();
            if (quote <= 0) return 0;
            int reservation = riskClient.reserve();
            if (reservation <= 0) return 0;
            return reservation;
        } catch (Timeout ignored) {
            return -1;
        }
    }
}
class Beans { static final RiskService ENTRY = new RiskService(new RiskClient()); }
