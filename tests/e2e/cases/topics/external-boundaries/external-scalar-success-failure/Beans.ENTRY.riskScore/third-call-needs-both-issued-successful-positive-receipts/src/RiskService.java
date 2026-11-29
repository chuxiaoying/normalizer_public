import normalizer.intrinsics.N;
class Timeout extends RuntimeException {}
class RiskClient {
    native int quote(int accountId) throws Timeout;
    native int reserve(int accountId, int quote) throws Timeout;
    native int publish(int reservation);
}
class RiskService {
    @N.External private final RiskClient riskClient;
    RiskService(RiskClient riskClient) { this.riskClient = riskClient; }
    int riskScore(int accountId, boolean enabled) {
        if (!enabled) return 0;
        try {
            int quote = riskClient.quote(accountId);
            if (quote <= 0) return 0;
            int reservation = riskClient.reserve(accountId, quote);
            if (reservation <= 0) return 0;
            return riskClient.publish(reservation);
        } catch (Timeout ignored) {
            return -1;
        }
    }
}
class Beans { static final RiskService ENTRY = new RiskService(new RiskClient()); }
